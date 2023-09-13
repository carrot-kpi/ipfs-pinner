use std::{env, process::exit, sync::Arc};

mod commons;
mod contracts;
mod db;
mod handler;
mod ipfs;
mod scanner;
mod telemetry;
mod utils;

use anyhow::Context;
use diesel::{
    r2d2::{ConnectionManager, Pool},
    PgConnection,
};
use diesel_migrations::{embed_migrations, EmbeddedMigrations, MigrationHarness};
use tokio::task::JoinSet;

pub const MIGRATIONS: EmbeddedMigrations = embed_migrations!("./migrations");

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

    let db_connection_manager =
        ConnectionManager::<PgConnection>::new(&config.db_connection_string);
    let db_connection_pool = match Pool::builder()
        .build(db_connection_manager)
        .context("could not build connection pool to the database")
    {
        Ok(db_connection_pool) => db_connection_pool,
        Err(error) => {
            tracing::error!("{:#}", error);
            exit(1);
        }
    };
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
    db_connection.run_pending_migrations(MIGRATIONS).unwrap();

    let ipfs_api_endpoint = Arc::new(
        reqwest::Url::parse(config.ipfs_api_endpoint.as_str())
            .context(format!("could not parse url {}", config.ipfs_api_endpoint))?,
    );
    tracing::info!("ipfs api endpoint: {}", config.ipfs_api_endpoint);

    let web3_storage_api_key = Arc::new(config.web3_storage_api_key);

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
            ipfs_api_endpoint.clone(),
            web3_storage_api_key.clone(),
            db_connection_pool.clone(),
        ));
    }

    // wait forever unless some task stops with an error
    while let Some(res) = join_set.join_next().await {
        return res.context("task unexpectedly stopped")?;
    }

    Ok(())
}
