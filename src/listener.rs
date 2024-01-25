use std::sync::Arc;

use anyhow::{anyhow, Context};
use async_trait::async_trait;
use backoff::ExponentialBackoffBuilder;
use carrot_commons::{data, http_client::HttpClient};
use diesel::{
    r2d2::{ConnectionManager, Pool},
    PgConnection,
};
use ethers::{
    abi::RawLog,
    contract::EthLogDecode,
    providers::{Http, Provider},
    types::{Log, U64},
};
use mibs::types::{Listener as MibsListener, Update};
use tracing::info_span;
use tracing_futures::Instrument;

use crate::{
    commons::STORE_CID_IPFS_MAX_ELAPSED_TIME,
    contracts::{
        factory::FactoryEvents, kpi_token::KPIToken, templates_manager::TemplatesManagerEvents,
    },
    db::models,
};

pub struct Listener {
    chain_id: u64,
    provider: Arc<Provider<Http>>,
    db_connection_pool: Pool<ConnectionManager<PgConnection>>,
    data_manager_http_client: Arc<HttpClient>,
    scanning_past: bool,
}

impl Listener {
    pub fn new(
        chain_id: u64,
        provider: Arc<Provider<Http>>,
        db_connection_pool: Pool<ConnectionManager<PgConnection>>,
        data_manager_http_client: Arc<HttpClient>,
    ) -> Self {
        Self {
            chain_id,
            provider,
            db_connection_pool,
            data_manager_http_client,
            scanning_past: true,
        }
    }

    async fn on_log(&self, log: Log) {
        let removed = log.removed.unwrap_or(false);

        let block_number = log.block_number.unwrap();
        match cid_from_log(log, self.provider.clone()).await {
            Ok(cid) => {
                if removed {
                    tracing::warn!(
                        "log that resulted in cid {} being pinned has now been removed: did a reorg happen?",
                        cid
                    );
                    return;
                }

                tokio::spawn(
                    store_cid_ipfs(
                        block_number,
                        cid.clone(),
                        self.data_manager_http_client.clone(),
                    )
                    .instrument(info_span!("storing", cid)),
                );
            }
            Err(error) => tracing::error!("could not extract cid from log - {}", error),
        }
    }

    async fn update_checkpoint_block_number(&self, block_number: u64) {
        let mut db_connection = match self.db_connection_pool.get() {
            Ok(db_connection) => db_connection,
            Err(err) => {
                tracing::error!("could not get new connection from pool: {:#}", err);
                return;
            }
        };
        if let Err(error) =
            models::Checkpoint::update(&mut db_connection, self.chain_id, block_number as i64)
        {
            tracing::error!("could not update snapshot block number - {:#}", error);
        }
    }
}

#[async_trait]
impl MibsListener for Listener {
    async fn on_update(&mut self, update: Update) {
        match update {
            Update::NewLog(log) => {
                self.on_log(log).await;
            }
            Update::PastBatchCompleted {
                from_block: _,
                to_block,
            } => {
                self.update_checkpoint_block_number(to_block).await;
            }
            Update::PastScanningCompleted => {
                tracing::info!("finished scanning past blocks");
                self.scanning_past = false;
            }
            Update::NewBlock(block_number) => {
                if !self.scanning_past {
                    self.update_checkpoint_block_number(block_number).await;
                }
            }
        }
    }
}

async fn cid_from_log(log: Log, provider: Arc<Provider<Http>>) -> anyhow::Result<String> {
    let raw_log = RawLog {
        topics: log.topics,
        data: log.data.to_vec(),
    };
    let cid_from_factory_event = match FactoryEvents::decode_log(&raw_log) {
        Ok(FactoryEvents::CreateTokenFilter(data)) => {
            let token = KPIToken::new(data.token, provider.clone());
            let description = token.description().call().await.context(format!(
                "could not get description cid for token 0x{:x}",
                data.token
            ))?;
            Some(description)
        }
        _ => None,
    };
    let cid = match cid_from_factory_event {
        Some(cid) => Ok(cid),
        None => match TemplatesManagerEvents::decode_log(&raw_log) {
            Ok(TemplatesManagerEvents::AddTemplateFilter(data)) => Ok(data.specification),
            Ok(TemplatesManagerEvents::UpdateTemplateSpecificationFilter(data)) => {
                Ok(data.new_specification)
            }
            Ok(TemplatesManagerEvents::UpgradeTemplateFilter(data)) => Ok(data.new_specification),
            _ => Err(anyhow!("could not decode event")),
        },
    }
    .context("an unexpected event was passed, bailing")?;

    Ok(cid)
}

async fn store_cid_ipfs(block_number: U64, cid: String, data_manager_http_client: Arc<HttpClient>) {
    tracing::info!("pinning cid {} detected at block {}", cid, block_number);

    match data::store_cid_ipfs_with_retry(
        cid.clone(),
        data_manager_http_client.clone(),
        ExponentialBackoffBuilder::new()
            .with_max_elapsed_time(Some(STORE_CID_IPFS_MAX_ELAPSED_TIME))
            .build(),
    )
    .await
    {
        Ok(_) => {}
        Err(err) => {
            tracing::error!(
                "could not store cid {cid} on ipfs through data manager service: {err:?}"
            );
        }
    }
}
