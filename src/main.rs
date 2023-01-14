mod commons;
mod contracts;
mod handler;
mod scanner;
mod telemetry;
mod utils;

use contracts::{
    factory::CreateTokenFilter,
    templates_manager::{
        AddTemplateFilter, UpdateTemplateSpecificationFilter, UpgradeTemplateFilter,
    },
};
use ethers::{
    contract::EthEvent,
    providers::{Middleware, Provider, StreamExt, Ws},
    types::Filter,
};
use eyre::{eyre, WrapErr};
use handler::{cid_from_log, pin_cids};
use std::{env, sync::Arc};
use surf::{Client, Config, Url};

#[cfg(feature = "dotenv")]
use dotenv::dotenv;

use crate::{
    commons::{SupportedChainId, FACTORY_INFO, KPI_TOKENS_MANAGER_INFO, ORACLES_MANAGER_INFO},
    telemetry::{get_subscriber, init_subscriber},
};

#[cfg(feature = "dotenv")]
fn load_env() {
    dotenv().ok();
}

// TODO: maybe directly add TheGraph's node as a peer
#[tokio::main]
async fn main() -> eyre::Result<()> {
    #[cfg(feature = "dotenv")]
    load_env();

    // initialize tracing
    init_subscriber(get_subscriber("info".into()));

    let ws_rpc_endpoint = env::var("WS_RPC_ENDPOINT").wrap_err("no websocket rpc endpoint")?;
    let ipfs_api_endpoint = env::var("IPFS_API_ENDPOINT").wrap_err("no ipfs api endpoint")?;
    let ipfs_pin_api_endpoint = Url::parse(ipfs_api_endpoint.as_str())
        .wrap_err("invalid url format for ipfs api endpoint")?;
    let ipfs_api_client: Client = Config::new()
        .set_base_url(ipfs_pin_api_endpoint)
        .try_into()
        .wrap_err("could not build http client")?;

    tracing::info!("ws rpc endpoint: {ws_rpc_endpoint}");
    tracing::info!("ipfs api endpoint: {ipfs_api_endpoint}");

    let provider = Arc::new(
        Provider::<Ws>::connect(ws_rpc_endpoint)
            .await
            .wrap_err("could not get ws provider")?,
    );

    let chain_id = provider
        .get_chainid()
        .await
        .wrap_err("could not get chain id")?;

    let supported_chain =
        SupportedChainId::try_from(chain_id.as_u32()).wrap_err("unsupported chain id")?;

    let block_number = provider
        .get_block_number()
        .await
        .wrap_err("could not get current block number")?;

    let factory_info = FACTORY_INFO
        .get(&supported_chain)
        .ok_or_else(|| eyre!("unsupported chain id"))?;
    let kpi_tokens_manager_info = KPI_TOKENS_MANAGER_INFO
        .get(&supported_chain)
        .ok_or_else(|| eyre!("unsupported chain id"))?;
    let oracles_manager_info = ORACLES_MANAGER_INFO
        .get(&supported_chain)
        .ok_or_else(|| eyre!("unsupported chain id"))?;

    tracing::info!("pinning by listening on chain id {}", chain_id);

    tokio::spawn(scanner::scan_past_blocks(
        factory_info,
        kpi_tokens_manager_info,
        oracles_manager_info,
        block_number.as_u32(),
        provider.clone(),
        ipfs_api_client.clone(),
    ));

    let filter = Filter::new()
        .address(vec![
            factory_info.address,
            kpi_tokens_manager_info.address,
            oracles_manager_info.address,
        ])
        .events(vec![
            CreateTokenFilter::abi_signature().into_owned(),
            AddTemplateFilter::abi_signature().into_owned(),
            UpdateTemplateSpecificationFilter::abi_signature().into_owned(),
            UpgradeTemplateFilter::abi_signature().into_owned(),
        ]);
    let mut stream = provider
        .subscribe_logs(&filter)
        .await
        .wrap_err("could not watch for logs")?;
    loop {
        if let Some(log) = stream.next().await {
            let block_number = log.block_number;
            match cid_from_log(log, provider.clone()).await {
                Ok(cid) => match pin_cids(vec![cid], ipfs_api_client.clone()).await {
                    Ok(pinned_cids) => {
                        tracing::info!(
                            "block {} - pinned  {} cids",
                            block_number.unwrap(),
                            pinned_cids.len()
                        )
                    }
                    Err(error) => tracing::error!("{}", error),
                },
                Err(error) => tracing::error!("{}", error),
            }
        }
    }
}
