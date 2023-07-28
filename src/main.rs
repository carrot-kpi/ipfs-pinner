use std::{env, sync::Arc};

mod commons;
mod contracts;
mod handler;
mod ipfs;
mod scanner;
mod telemetry;

use anyhow::{anyhow, Context};
use ethers::providers::{Middleware, Provider, Ws};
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

        let provider = Arc::new(
            Provider::<Ws>::connect_with_reconnects(ws_rpc_endpoint, usize::MAX)
                .await
                .context(format!("could not get ws provider for chain {chain_id}"))?,
        );

        let chain_id_from_provider = provider.get_chainid().await.context(format!(
            "could not get chain id from provider for chain {chain_id}"
        ))?;

        if chain_id != chain_id_from_provider.as_u32() {
            return Err(anyhow!("chain id mismatch, provider gave {chain_id_from_provider} while {chain_id} was expected"));
        }

        let block_number = provider.get_block_number().await.context(format!(
            "could not get current block number for chain {chain_id}"
        ))?;

        join_set.spawn(scanner::scan_blocks(
            chain_id,
            Arc::new(chain_config),
            block_number.as_u32(),
            provider.clone(),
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
