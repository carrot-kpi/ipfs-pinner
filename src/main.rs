mod commons;
mod contracts;
mod db;
mod listener;
mod telemetry;

use std::{env, num::NonZeroU32, path::PathBuf, process::exit, sync::Arc, time::Duration};

use anyhow::Context;
use carrot_commons::{
    config::{self},
    http_client::HttpClient,
};
use diesel_migrations::{embed_migrations, EmbeddedMigrations, MigrationHarness};
use ethers::{
    contract::EthEvent,
    providers::{Http, Provider},
    types::Filter,
};
use governor::{Quota, RateLimiter};
use mibs::{chain_config::ChainConfig, Mibs};

use crate::{
    commons::{Config, HTTP_TIMEOUT},
    contracts::{
        factory::CreateTokenFilter,
        templates_manager::{
            AddTemplateFilter, UpdateTemplateSpecificationFilter, UpgradeTemplateFilter,
        },
    },
    db::models,
    listener::Listener,
};

pub const MIGRATIONS: EmbeddedMigrations = embed_migrations!("./migrations");

const MAX_CALLS_PER_SECOND_WEB3_STORAGE: u32 = 3;
const DEFAULT_LOGS_POLLING_INTERVAL_SECONDS: u64 = 30;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    telemetry::init()?;

    let alt_config_path = if let Some(alt_config_path) = env::var("CONFIG_PATH").ok() {
        let mut path = PathBuf::new();
        path.push(alt_config_path);
        Some(path)
    } else {
        None
    };
    let config: Config =
        match config::get_config("ipfs-pinner", alt_config_path).context("could not read config") {
            Ok(config) => config,
            Err(error) => {
                tracing::error!("{:#}", error);
                exit(1);
            }
        };

    tracing::info!("connecting to database");
    let db_connection_pool = match db::connect(&config.db_connection_string) {
        Ok(db_connection_pool) => db_connection_pool,
        Err(error) => {
            tracing::error!("{:#}", error);
            exit(1);
        }
    };

    {
        let mut db_connection = match db_connection_pool
            .get()
            .context("could not get connection to database to run migrations")
        {
            Ok(db_connection) => db_connection,
            Err(error) => {
                tracing::error!("{:#}", error);
                exit(1);
            }
        };

        tracing::info!("running pending database migrations");
        db_connection.run_pending_migrations(MIGRATIONS).unwrap();
    }

    tracing::info!("ipfs api endpoint: {}", config.ipfs_api_endpoint);
    let ipfs_http_client = match HttpClient::builder(config.ipfs_api_endpoint, HTTP_TIMEOUT).build()
    {
        Ok(ipfs_http_client) => ipfs_http_client,
        Err(error) => {
            tracing::error!("{:#}", error);
            exit(1);
        }
    };
    let ipfs_http_client = Arc::new(ipfs_http_client);

    let web3_storage_http_client = config.web3_storage_api_key.map(|token| {
        let web3_storage_http_client =
            match HttpClient::builder("https://api.web3.storage", HTTP_TIMEOUT)
                .bearer_auth_token(token)
                .rate_limiter(RateLimiter::direct(Quota::per_second(
                    NonZeroU32::new(MAX_CALLS_PER_SECOND_WEB3_STORAGE).unwrap(),
                )))
                .build()
            {
                Ok(web3_storage_http_client) => web3_storage_http_client,
                Err(error) => {
                    tracing::error!("{:#}", error);
                    exit(1);
                }
            };
        let web3_storage_http_client = Arc::new(web3_storage_http_client);
        tracing::info!("web3.storage pinning is enabled");
        web3_storage_http_client
    });

    let mut mibs_builder = Mibs::builder();
    for (chain_id, chain_config) in config.chain_configs.into_iter() {
        let rpc_endpoint = chain_config.rpc_endpoint.as_str();

        tracing::info!(
            "setting up mibs config for chain with id {} with rpc endpoint: {}",
            chain_id,
            rpc_endpoint
        );

        let mut db_connection = db_connection_pool
            .clone()
            .get()
            .context("could not get database connection")?;
        let checkpoint_block = models::Checkpoint::get_for_chain_id(&mut db_connection, chain_id)
            .context("could not get checkpoint block")?
            .map(|checkpoint| {
                // realistically, the following should never happen
                u64::try_from(checkpoint.block_number).expect(
                    format!(
                        "could not convert checkpoint block number {} to unsigned integer",
                        checkpoint.block_number
                    )
                    .as_str(),
                )
            })
            .unwrap_or(chain_config.factory.deployment_block);
        drop(db_connection);

        let rpc_url = chain_config.rpc_endpoint;
        let provider = Arc::new(
            Provider::<Http>::try_from(rpc_url)
                .context(format!("could not get provider for chain {chain_id}"))?,
        );
        let listener = Listener::new(
            chain_id,
            provider.clone(),
            db_connection_pool.clone(),
            ipfs_http_client.clone(),
            web3_storage_http_client.clone(),
        );

        let chain_config_builder = ChainConfig::builder(
            chain_id,
            provider.clone(),
            checkpoint_block,
            Filter::new()
                .address(vec![
                    chain_config.factory.address,
                    chain_config.kpi_tokens_manager.address,
                    chain_config.oracles_manager.address,
                ])
                .events(vec![
                    CreateTokenFilter::abi_signature().into_owned(),
                    AddTemplateFilter::abi_signature().into_owned(),
                    UpdateTemplateSpecificationFilter::abi_signature().into_owned(),
                    UpgradeTemplateFilter::abi_signature().into_owned(),
                ]),
            listener,
        )
        .past_events_query_max_rps(Some(1))
        .past_events_query_range(chain_config.logs_blocks_range)
        .present_events_polling_interval(Duration::from_secs(
            chain_config
                .logs_polling_interval_seconds
                .unwrap_or(DEFAULT_LOGS_POLLING_INTERVAL_SECONDS),
        ))
        .skip_past(config.dev_mode);

        mibs_builder = mibs_builder.chain_config(chain_config_builder.build());
    }

    mibs_builder
        .build()
        .scan()
        .await
        .map_err(|err| anyhow::anyhow!(err))
}
