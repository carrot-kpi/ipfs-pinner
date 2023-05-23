use std::time::Duration;

use backoff::{future::retry, ExponentialBackoffBuilder};
use serde::Deserialize;

use crate::commons::HTTP_REQUEST_TIMEOUT;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct IPFSPinResponse {
    pins: Vec<String>,
}

pub fn pin_cids_with_retry_non_blocking(cids: Vec<String>, ipfs_api_client: surf::Client) -> () {
    if cids.len() == 0 {
        return;
    }

    tokio::spawn(async move {
        let query = cids
            .iter()
            .map(|cid| format!("arg={cid}"))
            .collect::<Vec<String>>()
            .join("&");
        match retry(
            ExponentialBackoffBuilder::new()
                .with_initial_interval(Duration::from_millis(HTTP_REQUEST_TIMEOUT))
                .with_max_elapsed_time(Some(Duration::from_secs(86_400)))
                .build(),
            || async {
                let IPFSPinResponse { pins } = ipfs_api_client
                    .post(format!("/api/v0/pin/add?{query}"))
                    .recv_json()
                    .await?;
                Ok(pins)
            },
        )
        .await
        {
            Ok(pins) => tracing::info!("pinned cids: {}", pins.join(",")),
            Err(error) => tracing::error!("could not pin cids: {} - {error}", cids.join(",")),
        }
    });
}
