use std::{collections::HashSet, num::NonZeroU32, sync::Arc, time::Duration};

use anyhow::Context;
use diesel::{
    r2d2::{ConnectionManager, Pool},
    PgConnection,
};
use ethers::{
    contract::EthEvent,
    providers::{Middleware, StreamExt},
    types::Filter,
};
use governor::{Quota, RateLimiter};
use tokio::{
    sync::{oneshot, Mutex},
    task::JoinSet,
};
use tracing::info_span;
use tracing_futures::Instrument;

use crate::{
    commons::ChainConfig,
    contracts::{
        factory::CreateTokenFilter,
        templates_manager::{
            AddTemplateFilter, UpdateTemplateSpecificationFilter, UpgradeTemplateFilter,
        },
    },
    db::models::{self},
    handler::cid_from_log,
    http_client::HttpClient,
    ipfs::pin_cids_with_retry_non_blocking,
    provider::get_provider,
};

// default blocks that are scanned per request
const DEFAULT_CHUNK_SIZE: u64 = 10_000;
const DEFAULT_LOGS_POLLING_INTERVAL_SECONDS: u64 = 60;

pub async fn scan_blocks(
    chain_id: u64,
    chain_config: Arc<ChainConfig>,
    ipfs_http_client: Arc<HttpClient>,
    web3_storage_http_client: Option<Arc<HttpClient>>,
    db_connection_pool: Pool<ConnectionManager<PgConnection>>,
) -> anyhow::Result<()> {
    // When the past indexer is running it has control over the checkpoint block number update.
    // This control is passed over to the present indexer only when the past indexer is finished
    // in order to avoid creating holes in the indexing history, In short: the checkpoint block number
    // must always be the minimum block number possible between what the present and past indexers
    // are currently analyzing in order to avoid outcomes resulting in a wrong history when the
    // service is restarted.
    // This dynamic is handled with a oneshot channel. When the past indexer has finished processing
    // its share, it communicates it to the present indexer which can then take over the checkpoint
    // block number updates.
    let (tx, rx) = oneshot::channel();

    let present_indexing_future = scan_future_blocks(
        rx,
        chain_id,
        chain_config.clone(),
        ipfs_http_client.clone(),
        web3_storage_http_client.clone(),
        db_connection_pool.clone(),
    )
    .instrument(tracing::info_span!("present-indexer", chain_id));

    let past_indexing_future = scan_past_blocks(
        tx,
        chain_id,
        chain_config.clone(),
        ipfs_http_client.clone(),
        web3_storage_http_client.clone(),
        db_connection_pool.clone(),
    )
    .instrument(tracing::info_span!("past-indexer", chain_id));

    let mut join_set = JoinSet::new();
    join_set.spawn(past_indexing_future);
    join_set.spawn(present_indexing_future);

    // wait forever unless some task stops with an error
    while let Some(join_result) = join_set.join_next().await {
        match join_result {
            Ok(result) => {
                if let Err(error) = result {
                    return Err(error);
                }
            }
            Err(err) => {
                return Err(anyhow::anyhow!(err));
            }
        }
    }

    Ok(())
}

async fn scan_past_blocks(
    sender: oneshot::Sender<bool>,
    chain_id: u64,
    chain_config: Arc<ChainConfig>,
    ipfs_http_client: Arc<HttpClient>,
    web3_storage_http_client: Option<Arc<HttpClient>>,
    db_connection_pool: Pool<ConnectionManager<PgConnection>>,
) -> anyhow::Result<()> {
    let provider = get_provider(chain_config.rpc_endpoint.clone(), chain_id).await?;
    let block_number = provider
        .get_block_number()
        .await
        .context(format!(
            "could not get current block number for chain {chain_id}"
        ))?
        .as_u64();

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
        });
    drop(db_connection);

    let factory_config = &chain_config.factory;
    let kpi_tokens_manager_config = &chain_config.kpi_tokens_manager;
    let oracles_manager_config = &chain_config.oracles_manager;

    let initial_block = checkpoint_block.unwrap_or(chain_config.factory.deployment_block);
    let mut from_block = initial_block;
    let full_range = block_number - initial_block;
    let chunk_size = chain_config.logs_blocks_range.unwrap_or(DEFAULT_CHUNK_SIZE);

    if full_range == 0 {
        tracing::info!("no past blocks to scan, skipping");
        yield_checkpoint_updates_ownership(sender)?;
        return Ok(());
    }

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
            ((to_block as f32 - initial_block as f32) / full_range as f32) * 100f32
        );
        pin_cids_with_retry_non_blocking(
            cids,
            ipfs_http_client.clone(),
            web3_storage_http_client.clone(),
        );

        let mut db_connection = db_connection_pool
            .get()
            .context("could not get new connection from pool")?;
        if let Err(error) =
            models::Checkpoint::update(&mut db_connection, chain_id, to_block as i64)
        {
            tracing::error!("could not update snapshot block number - {:#}", error);
        }

        if to_block == block_number {
            break;
        }
        from_block = to_block + 1;
    }

    yield_checkpoint_updates_ownership(sender)?;

    tracing::info!(
        "finished scanning past blocks, checkpoint updates ownership transferred to present indexer"
    );

    Ok(())
}

fn yield_checkpoint_updates_ownership(sender: oneshot::Sender<bool>) -> anyhow::Result<()> {
    sender.send(true).map_err(|err| {
        anyhow::anyhow!(
            "could not send checkpoint updates ownership message to present indexer: {:#}",
            err
        )
    })
}

async fn scan_future_blocks(
    receiver: oneshot::Receiver<bool>,
    chain_id: u64,
    chain_config: Arc<ChainConfig>,
    ipfs_http_client: Arc<HttpClient>,
    web3_storage_http_client: Option<Arc<HttpClient>>,
    db_connection_pool: Pool<ConnectionManager<PgConnection>>,
) -> anyhow::Result<()> {
    let update_snapshot_block_number = Arc::new(Mutex::new(false));
    tokio::spawn(
        message_receiver(receiver, update_snapshot_block_number.clone())
            .instrument(info_span!("message-receiver")),
    );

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

    let logs_polling_interval_seconds = chain_config
        .logs_polling_interval_seconds
        .unwrap_or(DEFAULT_LOGS_POLLING_INTERVAL_SECONDS);

    loop {
        tracing::info!("watching logs");

        let provider = get_provider(chain_config.rpc_endpoint.clone(), chain_id).await?;
        let mut stream = match provider
            .watch(&filter)
            .await
            .context("could not watch for logs")
        {
            Ok(watcher) => watcher
                .interval(Duration::from_secs(logs_polling_interval_seconds))
                .stream(),
            Err(error) => {
                tracing::error!("could not get filter watcher: {:#}", error);
                continue;
            }
        };

        while let Some(log) = stream.next().await {
            let removed = log.removed.unwrap_or(false);

            let block_number = log.block_number.unwrap();
            match cid_from_log(log, provider.clone()).await {
                Ok(cid) => {
                    if removed {
                        tracing::warn!(
                            "previously indexed log that resulted in cid {} being pinned has now been removed: did a reorg happen?",
                            cid
                        );
                        continue;
                    }

                    tracing::info!("block {} - detected cid {}, pinning", block_number, cid);
                    let mut cids = HashSet::new();
                    cids.insert(cid);
                    pin_cids_with_retry_non_blocking(
                        cids,
                        ipfs_http_client.clone(),
                        web3_storage_http_client.clone(),
                    );
                }
                Err(error) => tracing::error!("could not extract cid from log - {}", error),
            }

            if *update_snapshot_block_number.lock().await {
                let db_connection = &mut db_connection_pool
                    .get()
                    .context("could not get new connection from pool")?;
                if let Err(error) = models::Checkpoint::update(
                    db_connection,
                    chain_id,
                    block_number.as_u32() as i64,
                ) {
                    tracing::error!("could not update snapshot block number - {:#}", error);
                }
            }
        }
    }
}

async fn message_receiver(
    receiver: oneshot::Receiver<bool>,
    update_snapshot_block_number: Arc<Mutex<bool>>,
) {
    match receiver.await {
        Ok(value) => {
            if !value {
                panic!("snapshot updates ownership channel receiver received a false value: this should never happen");
            } else {
                *update_snapshot_block_number.lock().await = value;
                tracing::info!("snapshot updates ownership taken");
            }
        }
        Err(error) => {
            tracing::error!("error while receiving control over snapshot block number update from past indexer\n\n{:#}", error);
        }
    }
}
