use std::{env, sync::Arc, time::Duration};

mod commons;
mod contracts;
mod handler;
mod ipfs;
mod scanner;
mod telemetry;

use ethers::providers::{Middleware, Provider, Ws};
use eyre::WrapErr;
use surf::{Client, Config, Url};
use tokio::task::JoinSet;

// TODO: maybe directly add TheGraph's node as a peer
#[tokio::main]
async fn main() -> eyre::Result<()> {
    #[cfg(feature = "dotenv")]
    load_env();

    telemetry::init()?;

    let alt_config_path = env::var("CONFIG_PATH").ok();
    let config = commons::get_config(alt_config_path)?;

    let ipfs_api_endpoint = config.ipfs_api_endpoint.as_str();

    let ipfs_api_client: Client = Config::new()
        .set_base_url(
            Url::parse(ipfs_api_endpoint).wrap_err("invalid url format for ipfs api endpoint")?,
        )
        .set_timeout(Some(Duration::from_millis(commons::HTTP_REQUEST_TIMEOUT)))
        .try_into()
        .wrap_err("could not build http client")?;

    tracing::info!("ipfs api endpoint: {ipfs_api_endpoint}");

    let mut join_set = JoinSet::new();
    for (chain_id, chain_config) in config.chain_configs.into_iter() {
        let ws_rpc_endpoint = chain_config.ws_rpc_endpoint.as_str();

        tracing::info!(
            "setting up listener for chain with id {chain_id} with ws rpc endpoint: {ws_rpc_endpoint}"
        );

        let provider = Arc::new(
            Provider::<Ws>::connect(ws_rpc_endpoint)
                .await
                .wrap_err(format!("could not get ws provider for chain {chain_id}"))?,
        );

        let chain_id_from_provider = provider.get_chainid().await.wrap_err(format!(
            "could not get chain id from provider for chain {chain_id}"
        ))?;

        if chain_id != chain_id_from_provider.as_u32() {
            return Err(eyre::eyre!("chain id mismatch, provider gave {chain_id_from_provider} while {chain_id} was expected"));
        }

        let block_number = provider.get_block_number().await.wrap_err(format!(
            "could not get current block number for chain {chain_id}"
        ))?;

        join_set.spawn(scanner::scan_blocks(
            chain_id,
            Arc::new(chain_config),
            block_number.as_u32(),
            provider.clone(),
            Arc::new(ipfs_api_client.clone()),
        ));
    }

    // wait forever unless some task stops with an error
    while let Some(res) = join_set.join_next().await {
        return res.wrap_err("task unexpectedly stopped")?;
    }

    Ok(())
}
