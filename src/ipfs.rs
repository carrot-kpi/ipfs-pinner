use std::{sync::Arc, time::Duration};

use backoff::{future::retry, ExponentialBackoffBuilder};
use eyre::WrapErr;
use serde::Deserialize;
use tracing_futures::Instrument;

use crate::commons::HTTP_REQUEST_TIMEOUT;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct IPFSPinResponse {
    pins: Vec<String>,
}

pub fn pin_cids_with_retry_non_blocking(
    cids: Vec<String>,
    ipfs_api_client: Arc<surf::Client>,
    web3_storage_api_client: Arc<Option<surf::Client>>,
) {
    if cids.len() == 0 {
        return;
    }

    let future = pin_cids(cids, ipfs_api_client, web3_storage_api_client).in_current_span();
    tokio::spawn(future);
}

async fn pin_cids(
    cids: Vec<String>,
    ipfs_api_client: Arc<surf::Client>,
    web3_storage_api_client: Arc<Option<surf::Client>>,
) -> bool {
    for cid in cids.iter() {
        match retry(
            ExponentialBackoffBuilder::new()
                .with_initial_interval(Duration::from_millis(HTTP_REQUEST_TIMEOUT))
                .with_max_elapsed_time(Some(Duration::from_secs(86_400)))
                .build(),
            || async {
                let IPFSPinResponse { pins } = ipfs_api_client
                    .post(format!("/api/v0/pin/add?arg={cid}"))
                    .recv_json::<IPFSPinResponse>()
                    .await
                    .map_err(|e| eyre::eyre!(e))
                    .wrap_err("could not pin to local ipfs node")?;

                // if a web3.storage api client is available, perform replication there
                if web3_storage_api_client.is_some() {
                    // TODO: implement
                }

                Ok(pins)
            },
        )
        .await
        {
            Ok(pins) => tracing::info!("pinned cids: {}", pins.join(",")),
            Err(error) => tracing::error!("could not pin cids: {} - {error}", cids.join(",")),
        }
    }

    return true;
}
