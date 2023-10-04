use std::{collections::HashSet, num::NonZeroU32, sync::Arc, time::Duration};

use anyhow::{anyhow, Context};
use backoff::{future::retry, ExponentialBackoffBuilder};
use governor::{Quota, RateLimiter};
use reqwest::Body;
use serde::Deserialize;
use tracing_futures::Instrument;

use crate::commons::HTTP_REQUEST_TIMEOUT;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PinResponse {
    pins: Vec<String>,
}

#[derive(Deserialize)]
struct CARUploadResponse {
    cid: String,
}

pub fn pin_cids_with_retry_non_blocking(
    cids: HashSet<String>,
    ipfs_api_endpoint: Arc<reqwest::Url>,
    web3_storage_api_key: Arc<Option<String>>,
) {
    if cids.len() == 0 {
        return;
    }

    let future = pin_cids(cids, ipfs_api_endpoint, web3_storage_api_key).in_current_span();
    tokio::spawn(future);
}

async fn pin_cids(
    cids: HashSet<String>,
    ipfs_api_endpoint: Arc<reqwest::Url>,
    web3_storage_api_key: Arc<Option<String>>,
) -> anyhow::Result<()> {
    let cids_vec = cids.into_iter().collect();

    pin_cids_locally(ipfs_api_endpoint.clone(), &cids_vec).await?;

    // if a web3.storage api client is available, perform replication there
    if let Some(key) = web3_storage_api_key.as_ref() {
        pin_cids_web3_storage(ipfs_api_endpoint.clone(), key, &cids_vec).await?;
    }

    return Ok(());
}

async fn pin_cids_locally(
    ipfs_api_endpoint: Arc<reqwest::Url>,
    cids: &Vec<String>,
) -> anyhow::Result<()> {
    for cid in cids.iter() {
        let operation = || async {
            // get raw pin response
            let pin_response = match reqwest::Client::new()
                .post(
                    ipfs_api_endpoint
                        .join(format!("/api/v0/pin/add?arg={cid}").as_str())
                        .context("could not join ipfs api base endpoint and path")?,
                )
                .timeout(Duration::from_millis(HTTP_REQUEST_TIMEOUT))
                .send()
                .await
                .map_err(|e| anyhow!(e))
                .context(format!("could not pin {cid} to local ipfs node"))
            {
                Ok(res) => res,
                Err(err) => {
                    tracing::error!("{}", err);
                    return Err(backoff::Error::Transient {
                        err,
                        retry_after: None,
                    });
                }
            };

            // convert pin response to json
            let PinResponse { pins } = match pin_response
                .json::<PinResponse>()
                .await
                .map_err(|e| anyhow!(e))
                .context(format!(
                    "could not convert local pin response for {cid} to json"
                )) {
                Ok(res) => res,
                Err(err) => {
                    tracing::error!("{}", err);
                    return Err(backoff::Error::Transient {
                        err,
                        retry_after: None,
                    });
                }
            };

            Ok(pins)
        };

        match retry(
            ExponentialBackoffBuilder::new()
                .with_max_elapsed_time(Some(Duration::from_secs(86_400)))
                .build(),
            operation,
        )
        .await
        {
            Ok(pins) => tracing::info!("pinned cids: {}", pins.join(",")),
            Err(error) => tracing::error!("could not pin cids: {} - {}", cids.join(", "), error),
        }
    }

    Ok(())
}

async fn pin_cids_web3_storage(
    ipfs_api_endpoint: Arc<reqwest::Url>,
    web3_storage_api_key: &String,
    cids: &Vec<String>,
) -> anyhow::Result<()> {
    // limit requests to web3.storage to a maximum of 2 per second
    let rate_limiter = RateLimiter::direct(Quota::per_second(NonZeroU32::new(2u32).unwrap()));

    for cid in cids.iter() {
        let operation = || async {
            // export dag from ipfs
            let car_response = match reqwest::Client::new()
                .post(
                    ipfs_api_endpoint
                        .join(format!("/api/v0/dag/export?arg={cid}&progress=false").as_str())
                        .context("could not join ipfs api base endpoint and path")?,
                )
                .timeout(Duration::from_millis(HTTP_REQUEST_TIMEOUT))
                .send()
                .await
                .map_err(|e| anyhow!(e))
                .context(format!("could not get car for {cid}"))
            {
                Ok(res) => res,
                Err(err) => {
                    tracing::error!("{}", err);
                    return Err(backoff::Error::Transient {
                        err,
                        retry_after: None,
                    });
                }
            };

            // apply rate limiting
            rate_limiter.until_ready().await;

            // upload car to web3.storage
            let car_upload_response = match reqwest::Client::new()
                .post("https://api.web3.storage/car")
                .bearer_auth(web3_storage_api_key)
                .timeout(Duration::from_millis(HTTP_REQUEST_TIMEOUT))
                .body(Body::wrap_stream(car_response.bytes_stream()))
                .send()
                .await
                .map_err(|e| anyhow!(e))
            {
                Ok(res) => res,
                Err(err) => {
                    tracing::error!("could not pin {} to web3.storage\n\n{:#}", cid, err);
                    return Err(backoff::Error::Transient {
                        err,
                        retry_after: None,
                    });
                }
            };

            let car_upload_response = match car_upload_response
                .json::<CARUploadResponse>()
                .await
                .map_err(|e| anyhow!(e))
            {
                Ok(res) => res,
                Err(err) => {
                    tracing::error!(
                        "could not convert web3.storage response for {} to json\n\n{:#}",
                        cid,
                        err
                    );
                    return Err(backoff::Error::Transient {
                        err,
                        retry_after: None,
                    });
                }
            };

            // check if cids are matching
            if car_upload_response.cid != *cid {
                return Err(backoff::Error::Transient {
                    err: anyhow!("cid mismatch between local pin and web3.storage"),
                    retry_after: None,
                });
            }

            Ok(cid)
        };

        match retry(
            ExponentialBackoffBuilder::new()
                .with_max_elapsed_time(Some(Duration::from_secs(86_400)))
                .build(),
            operation,
        )
        .await
        {
            Ok(pin) => tracing::info!("backed up cid on web3.storage: {}", pin),
            Err(error) => tracing::error!("could back up cid on web3.storage - {}", error),
        }
    }

    Ok(())
}
