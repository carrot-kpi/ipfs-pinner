use std::{env, num::NonZeroU32, process::exit, sync::Arc};

mod commons;
mod contracts;
mod db;
mod handler;
mod http_client;
mod ipfs;
mod scanner;
mod telemetry;
mod utils;

use anyhow::Context;
use diesel_migrations::{embed_migrations, EmbeddedMigrations, MigrationHarness};
use governor::{Quota, RateLimiter};
use http_client::HttpClient;
use tokio::task::JoinSet;

pub const MIGRATIONS: EmbeddedMigrations = embed_migrations!("./migrations");

const MAX_CALLS_PER_SECOND_WEB3_STORAGE: u32 = 3;

// TODO: maybe directly add TheGraph's node as a peer
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    telemetry::init()?;

    let alt_config_path = env::var("CONFIG_PATH").ok();
    let config = match commons::get_config(alt_config_path).context("could not read config") {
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
    let ipfs_http_client = match HttpClient::builder()
        .base_url(config.ipfs_api_endpoint.to_owned())
        .build()
    {
        Ok(ipfs_http_client) => ipfs_http_client,
        Err(error) => {
            tracing::error!("{:#}", error);
            exit(1);
        }
    };
    let ipfs_http_client = Arc::new(ipfs_http_client);

    let web3_storage_http_client = config.web3_storage_api_key.map(|token| {
        let web3_storage_http_client = match HttpClient::builder()
            .base_url("https://api.web3.storage".to_owned())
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

    let mut join_set = JoinSet::new();
    for (chain_id, chain_config) in config.chain_configs.into_iter() {
        let ws_rpc_endpoint = chain_config.ws_rpc_endpoint.as_str();

        tracing::info!(
            "setting up listener for chain with id {} with ws rpc endpoint: {}",
            chain_id,
            ws_rpc_endpoint
        );

        join_set.spawn(scanner::scan_blocks(
            chain_id,
            Arc::new(chain_config),
            ipfs_http_client.clone(),
            web3_storage_http_client.clone(),
            db_connection_pool.clone(),
        ));
    }

    // wait forever unless some task stops with an error
    while let Some(res) = join_set.join_next().await {
        return res.context("task unexpectedly stopped")?;
    }

    Ok(())
}
