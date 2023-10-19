use std::{collections::HashSet, sync::Arc};

use async_trait::async_trait;
use diesel::{
    r2d2::{ConnectionManager, Pool},
    PgConnection,
};
use ethers::types::Log;
use mibs::{
    chain_config::ChainConfig,
    types::{Listener as MibsListener, Provider, Update},
};

use crate::{
    db::models,
    http_client::HttpClient,
    ipfs::{cid_from_log, pin_cids_with_retry_non_blocking},
};

pub struct Listener {
    db_connection_pool: Pool<ConnectionManager<PgConnection>>,
    scanning_past: bool,
    ipfs_http_client: Arc<HttpClient>,
    web3_storage_http_client: Option<Arc<HttpClient>>,
}

impl Listener {
    pub fn new(
        db_connection_pool: Pool<ConnectionManager<PgConnection>>,
        ipfs_http_client: Arc<HttpClient>,
        web3_storage_http_client: Option<Arc<HttpClient>>,
    ) -> Self {
        Self {
            db_connection_pool,
            ipfs_http_client,
            web3_storage_http_client,
            scanning_past: true,
        }
    }

    async fn on_log(&self, provider: Arc<Provider>, log: Log) {
        let removed = log.removed.unwrap_or(false);

        let block_number = log.block_number.unwrap();
        match cid_from_log(log, provider.clone()).await {
            Ok(cid) => {
                if removed {
                    tracing::warn!(
                        "log that resulted in cid {} being pinned has now been removed: did a reorg happen?",
                        cid
                    );
                    return;
                }

                tracing::info!("detected cid {} at block {}, pinning", block_number, cid);
                let mut cids = HashSet::new();
                cids.insert(cid);
                pin_cids_with_retry_non_blocking(
                    cids,
                    self.ipfs_http_client.clone(),
                    self.web3_storage_http_client.clone(),
                );
            }
            Err(error) => tracing::error!("could not extract cid from log - {}", error),
        }
    }

    async fn update_checkpoint_block_number(&self, chain_id: u64, block_number: u64) {
        let mut db_connection = match self.db_connection_pool.get() {
            Ok(db_connection) => db_connection,
            Err(err) => {
                tracing::error!("could not get new connection from pool: {:#}", err);
                return;
            }
        };
        if let Err(error) =
            models::Checkpoint::update(&mut db_connection, chain_id, block_number as i64)
        {
            tracing::error!("could not update snapshot block number - {:#}", error);
        }
    }
}

#[async_trait]
impl MibsListener for Listener {
    async fn on_update(
        &mut self,
        provider: Arc<Provider>,
        chain_config: &ChainConfig,
        update: Update,
    ) {
        match update {
            Update::NewLog(log) => {
                self.on_log(provider.clone(), log).await;
            }
            Update::PastBatchCompleted {
                from_block,
                to_block,
                progress_percentage,
            } => {
                if progress_percentage == 100f32 {
                    tracing::info!("finished scanning past blocks");
                    self.scanning_past = false;
                } else {
                    tracing::info!(
                        "{} -> {} - scanned {}% of past blocks",
                        from_block,
                        to_block,
                        progress_percentage
                    );
                }

                self.update_checkpoint_block_number(chain_config.id, to_block)
                    .await;
            }
            Update::NewBlock(block_number) => {
                if !self.scanning_past {
                    self.update_checkpoint_block_number(chain_config.id, block_number)
                        .await;
                }
            }
        }
    }
}
