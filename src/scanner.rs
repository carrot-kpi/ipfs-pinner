use std::{collections::HashSet, num::NonZeroU32, sync::Arc};

use anyhow::Context;
use ethers::{
    contract::EthEvent,
    providers::{Middleware, StreamExt},
    types::Filter,
};
use governor::{Quota, RateLimiter};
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
    utils::get_ws_provider,
};

// default blocks that are scanned per request
const DEFAULT_CHUNK_SIZE: u32 = 10_000;

pub async fn scan_blocks(
    chain_id: u32,
    chain_config: Arc<ChainConfig>,
    ipfs_api_endpoint: Arc<reqwest::Url>,
    web3_storage_api_key: Arc<Option<String>>,
) -> anyhow::Result<()> {
    let past_indexing_future = scan_past_blocks(
        chain_id,
        chain_config.clone(),
        ipfs_api_endpoint.clone(),
        web3_storage_api_key.clone(),
    )
    .instrument(tracing::error_span!("past-indexer", chain_id));

    let present_indexing_future = scan_future_blocks(
        chain_id,
        chain_config.clone(),
        ipfs_api_endpoint.clone(),
        web3_storage_api_key.clone(),
    )
    .instrument(tracing::error_span!("present-indexer", chain_id));

    let mut join_set = JoinSet::new();
    join_set.spawn(past_indexing_future);
    join_set.spawn(present_indexing_future);

    // wait forever unless some task stops with an error
    while let Some(res) = join_set.join_next().await {
        let res2 = res.context("error while joining tasks")?;
        res2.context("task unexpectedly stopped")?;
    }

    Ok(())
}

async fn scan_past_blocks(
    chain_id: u32,
    chain_config: Arc<ChainConfig>,
    ipfs_api_endpoint: Arc<reqwest::Url>,
    web3_storage_api_key: Arc<Option<String>>,
) -> anyhow::Result<()> {
    let provider = get_ws_provider(chain_config.ws_rpc_endpoint.clone(), chain_id).await?;
    let block_number = provider
        .get_block_number()
        .await
        .context(format!(
            "could not get current block number for chain {chain_id}"
        ))?
        .as_u32();

    let factory_config = &chain_config.factory;
    let kpi_tokens_manager_config = &chain_config.kpi_tokens_manager;
    let oracles_manager_config = &chain_config.oracles_manager;

    let mut from_block = factory_config.deployment_block;
    let full_range = block_number - from_block;
    let chunk_size = chain_config.logs_blocks_range.unwrap_or(DEFAULT_CHUNK_SIZE);

    tracing::info!(
        "pinning from {} past blocks, analyzing {} blocks at a time",
        block_number - from_block,
        chunk_size
    );

    let rate_limiter = RateLimiter::direct(Quota::per_second(NonZeroU32::new(1u32).unwrap()));

    loop {
        let to_block = if from_block + chunk_size > block_number {
            block_number
        } else {
            from_block + chunk_size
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

        // apply rate limiting
        rate_limiter.until_ready().await;

        let logs = match provider.get_logs(&filter).await {
            Ok(logs) => logs,
            Err(error) => {
                tracing::error!(
                    "error fetching logs from block {} to {}: {:#}",
                    from_block,
                    to_block,
                    error
                );
                continue;
            }
        };

        let mut cids = HashSet::new();
        for log in logs.into_iter() {
            cids.insert(match cid_from_log(log, provider.clone()).await {
                Ok(cid) => cid,
                Err(error) => {
                    tracing::error!("{}", error);
                    continue;
                }
            });
        }

        tracing::info!(
            "{} -> {} - {} pins detected - scanned {}% of past blocks",
            from_block,
            to_block,
            cids.len(),
            ((to_block as f32 - factory_config.deployment_block as f32) / full_range as f32)
                * 100f32
        );
        pin_cids_with_retry_non_blocking(
            cids,
            ipfs_api_endpoint.clone(),
            web3_storage_api_key.clone(),
        );

        if to_block == block_number {
            break;
        }
        from_block = to_block + 1;
    }

    Ok(())
}

async fn scan_future_blocks(
    chain_id: u32,
    chain_config: Arc<ChainConfig>,
    ipfs_api_endpoint: Arc<reqwest::Url>,
    web3_storage_api_key: Arc<Option<String>>,
) -> anyhow::Result<()> {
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
        tracing::info!("watching logs");

        let provider = get_ws_provider(chain_config.ws_rpc_endpoint.clone(), chain_id).await?;
        let mut stream = match provider
            .subscribe_logs(&filter)
            .await
            .context("could not watch for logs")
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
                    tracing::info!("block {} - detected cid {}, pinning", block_number, cid);
                    let mut cids = HashSet::new();
                    cids.insert(cid);
                    pin_cids_with_retry_non_blocking(
                        cids,
                        ipfs_api_endpoint.clone(),
                        web3_storage_api_key.clone(),
                    );
                }
                Err(error) => tracing::error!("could not extract cid from log - {}", error),
            }
        }
    }
}
