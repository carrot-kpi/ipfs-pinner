use std::sync::Arc;

use ethers::{
    contract::EthEvent,
    providers::{Middleware, Provider, StreamExt, Ws},
    types::Filter,
};
use eyre::WrapErr;
use tokio::task::JoinSet;
use tracing_futures::Instrument;

use crate::{
    commons::ChainConfig,
    contracts::{
        factory::CreateTokenFilter,
        templates_manager::{
            AddTemplateFilter, UpdateTemplateSpecificationFilter, UpgradeTemplateFilter,
        },
    },
    handler::cid_from_log,
    ipfs::pin_cids_with_retry_non_blocking,
};

// blocks that are scanned per request
const CHUNK_SIZE: u32 = 10_000;

pub async fn scan_blocks(
    chain_id: u32,
    chain_config: Arc<ChainConfig>,
    block_number: u32,
    provider: Arc<Provider<Ws>>,
    ipfs_api_client: Arc<surf::Client>,
) -> eyre::Result<()> {
    let past_indexing_future = scan_past_blocks(
        chain_config.clone(),
        block_number,
        provider.clone(),
        ipfs_api_client.clone(),
    )
    .instrument(tracing::error_span!("past-indexer", chain_id));

    let present_indexing_future = scan_future_blocks(
        chain_config.clone(),
        provider.clone(),
        ipfs_api_client.clone(),
    )
    .instrument(tracing::error_span!("present-indexer", chain_id));

    let mut join_set = JoinSet::new();
    join_set.spawn(past_indexing_future);
    join_set.spawn(present_indexing_future);

    // wait forever unless some task stops with an error
    while let Some(res) = join_set.join_next().await {
        res.wrap_err("task unexpectedly stopped")?;
    }

    Ok(())
}

async fn scan_past_blocks(
    chain_config: Arc<ChainConfig>,
    until_block: u32,
    provider: Arc<Provider<Ws>>,
    ipfs_api_client: Arc<surf::Client>,
) {
    let factory_config = &chain_config.factory;
    let kpi_tokens_manager_config = &chain_config.kpi_tokens_manager;
    let oracles_manager_config = &chain_config.oracles_manager;

    let mut from_block = factory_config.deployment_block;
    let full_range = until_block - from_block;

    tracing::info!("pinning from {} past blocks", until_block - from_block);

    loop {
        let to_block = if from_block + CHUNK_SIZE > until_block {
            until_block
        } else {
            from_block + CHUNK_SIZE
        };

        let filter = Filter::new()
            .address(vec![
                factory_config.address,
                kpi_tokens_manager_config.address,
                oracles_manager_config.address,
            ])
            .events(vec![
                CreateTokenFilter::abi_signature().into_owned(),
                AddTemplateFilter::abi_signature().into_owned(),
                UpdateTemplateSpecificationFilter::abi_signature().into_owned(),
                UpgradeTemplateFilter::abi_signature().into_owned(),
            ])
            .from_block(from_block)
            .to_block(to_block);

        let logs = match provider.get_logs(&filter).await {
            Ok(logs) => logs,
            Err(error) => {
                tracing::error!(
                    "error fetching logs from block {} to {}: {}",
                    from_block,
                    to_block,
                    error
                );
                continue;
            }
        };

        let mut cids = vec![];
        for log in logs.into_iter() {
            cids.push(match cid_from_log(log, provider.clone()).await {
                Ok(cid) => cid,
                Err(error) => {
                    tracing::error!("{}", error);
                    continue;
                }
            });
        }

        tracing::info!(
            "{from_block} -> {to_block} - {} pins detected - scanned {}% of past blocks",
            cids.len(),
            ((to_block as f32 - factory_config.deployment_block as f32) / full_range as f32)
                * 100f32
        );
        pin_cids_with_retry_non_blocking(cids, ipfs_api_client.clone(), Arc::new(None));

        if to_block == until_block {
            break;
        }
        from_block = to_block + 1;
    }
}

async fn scan_future_blocks(
    chain_config: Arc<ChainConfig>,
    provider: Arc<Provider<Ws>>,
    ipfs_api_client: Arc<surf::Client>,
) {
    tracing::info!("pinning from present blocks");

    let filter = Filter::new()
        .address(vec![
            (&chain_config.factory).address,
            (&chain_config.kpi_tokens_manager).address,
            (&chain_config.oracles_manager).address,
        ])
        .events(vec![
            CreateTokenFilter::abi_signature().into_owned(),
            AddTemplateFilter::abi_signature().into_owned(),
            UpdateTemplateSpecificationFilter::abi_signature().into_owned(),
            UpgradeTemplateFilter::abi_signature().into_owned(),
        ]);

    loop {
        let mut stream = match provider
            .subscribe_logs(&filter)
            .await
            .wrap_err("could not watch for logs")
        {
            Ok(stream) => stream,
            Err(error) => {
                tracing::error!("could not get ws provider: {}", error);
                continue;
            }
        };

        while let Some(log) = stream.next().await {
            let block_number = log.block_number.unwrap();
            match cid_from_log(log, provider.clone()).await {
                Ok(cid) => {
                    tracing::info!("block {block_number} - detected cid {cid}, pinning");
                    pin_cids_with_retry_non_blocking(
                        vec![cid],
                        ipfs_api_client.clone(),
                        Arc::new(None),
                    );
                }
                Err(error) => tracing::error!("could not extract cid from log - {error}"),
            }
        }
    }
}
