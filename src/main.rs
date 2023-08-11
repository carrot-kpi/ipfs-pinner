use std::{env, sync::Arc};

mod commons;
mod contracts;
mod handler;
mod ipfs;
mod scanner;
mod telemetry;
mod utils;

use anyhow::Context;
use tokio::task::JoinSet;

// TODO: maybe directly add TheGraph's node as a peer
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    telemetry::init()?;

    let alt_config_path = env::var("CONFIG_PATH").ok();
    let config = commons::get_config(alt_config_path)?;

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
        ));
    }

    // wait forever unless some task stops with an error
    while let Some(res) = join_set.join_next().await {
        return res.context("task unexpectedly stopped")?;
    }

    Ok(())
}
