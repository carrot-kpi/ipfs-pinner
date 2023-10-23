use std::{collections::HashSet, sync::Arc, time::Duration};

use anyhow::{anyhow, Context};
use backoff::{future::retry, ExponentialBackoffBuilder};
use ethers::{
    abi::RawLog,
    contract::EthLogDecode,
    providers::{Http, Provider},
    types::Log,
};
use reqwest::{Body, Method};
use serde::Deserialize;
use tracing_futures::Instrument;

use crate::{
    commons::HTTP_REQUEST_TIMEOUT,
    contracts::{
        factory::FactoryEvents, kpi_token::KPIToken, templates_manager::TemplatesManagerEvents,
    },
    http_client::HttpClient,
};

pub async fn cid_from_log(log: Log, provider: Arc<Provider<Http>>) -> anyhow::Result<String> {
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

pub fn pin_cids_with_retry_non_blocking(
    cids: HashSet<String>,
    ipfs_http_client: Arc<HttpClient>,
    web3_storage_http_client: Option<Arc<HttpClient>>,
) {
    if cids.len() == 0 {
        return;
    }

    let future = pin_cids(
        cids,
        ipfs_http_client.clone(),
        web3_storage_http_client.clone(),
    )
    .in_current_span();
    tokio::spawn(future);
}

async fn pin_cids(
    cids: HashSet<String>,
    ipfs_http_client: Arc<HttpClient>,
    web3_storage_http_client: Option<Arc<HttpClient>>,
) -> anyhow::Result<()> {
    let cids_vec = Arc::new(cids.into_iter().collect::<Vec<String>>());

    pin_cids_locally(ipfs_http_client.clone(), cids_vec.clone()).await?;

    // if a web3.storage api client is available, perform replication there
    if let Some(web3_storage_http_client) = web3_storage_http_client {
        pin_on_web3_storage_with_retry(
            ipfs_http_client.clone(),
            web3_storage_http_client.clone(),
            cids_vec.clone(),
        )
        .await?;
    }

    return Ok(());
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PinResponse {
    pins: Vec<String>,
}

async fn pin_cids_locally(
    ipfs_http_client: Arc<HttpClient>,
    cids: Arc<Vec<String>>,
) -> anyhow::Result<()> {
    for cid in cids.iter() {
        let operation = || async {
            // get raw pin response
            let request = match ipfs_http_client
                .request(Method::POST, format!("/api/v0/pin/add?arg={cid}"))
                .await
            {
                Ok(req) => req,
                Err(err) => {
                    tracing::warn!(
                        "error while trying to prepare a request to pin {} to the local node, retrying: {:#}",
                        cid,
                        err
                    );
                    return Err(backoff::Error::Transient {
                        err: anyhow!(err),
                        retry_after: None,
                    });
                }
            };

            let response = match request
                .timeout(Duration::from_millis(HTTP_REQUEST_TIMEOUT))
                .send()
                .await
            {
                Ok(req) => req,
                Err(err) => {
                    tracing::warn!(
                        "error while trying to pin {} to the local node, retrying: {:#}",
                        cid,
                        err
                    );
                    return Err(backoff::Error::Transient {
                        err: anyhow!(err),
                        retry_after: None,
                    });
                }
            };

            // convert pin response to json
            let PinResponse { pins } = match response.json::<PinResponse>().await {
                Ok(res) => res,
                Err(err) => {
                    tracing::warn!("error converting the local pin response for cid {} to json, retrying: {:#}", cid, err);
                    return Err(backoff::Error::Transient {
                        err: anyhow!(err),
                        retry_after: None,
                    });
                }
            };

            Ok(pins)
        };

        match retry(
            ExponentialBackoffBuilder::new()
                .with_max_elapsed_time(Some(Duration::from_secs(6_000)))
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

#[derive(Deserialize)]
struct CARUploadResponse {
    cid: String,
}

async fn pin_on_web3_storage_with_retry(
    ipfs_http_client: Arc<HttpClient>,
    web3_storage_http_client: Arc<HttpClient>,
    cids: Arc<Vec<String>>,
) -> anyhow::Result<()> {
    for cid in cids.iter() {
        let operation = || async {
            // export car from ipfs
            let car_response = ipfs_http_client
                .request(
                    Method::POST,
                    format!("/api/v0/dag/export?arg={cid}&progress=false"),
                )
                .await
                .map_err(|err| {
                    tracing::warn!(
                        "could not prepare request to get car for {}, retrying: {:#}",
                        cid,
                        err
                    );
                    backoff::Error::Transient {
                        err: anyhow::anyhow!(err),
                        retry_after: None,
                    }
                })?
                .send()
                .await
                .map_err(|err| {
                    tracing::warn!("could not get car for {}, retrying: {:#}", cid, err);
                    backoff::Error::Transient {
                        err: anyhow::anyhow!(err),
                        retry_after: None,
                    }
                })?;

            // upload car to web3.storage
            let car_upload_response = web3_storage_http_client
                .request(Method::POST, "/car")
                .await
                .map_err(|err| {
                    tracing::warn!(
                "could not prepare request to upload car to web3.storage for {}, retrying: {:#}",
                cid,
                err
            );
                    backoff::Error::Transient {
                        err: anyhow::anyhow!(err),
                        retry_after: None,
                    }
                })?
                .body(Body::wrap_stream(car_response.bytes_stream()))
                .send()
                .await
                .map_err(|err| {
                    tracing::warn!("could not pin {} to web3.storage, retrying: {:#}", cid, err);
                    backoff::Error::Transient {
                        err: anyhow::anyhow!(err),
                        retry_after: None,
                    }
                })?;

            let car_upload_response = car_upload_response
                .json::<CARUploadResponse>()
                .await
                .map_err(|err| {
                    tracing::warn!(
                        "could not convert web3.storage response for {} to json, retrying: {:#}",
                        cid,
                        err
                    );
                    backoff::Error::Transient {
                        err: anyhow::anyhow!(err),
                        retry_after: None,
                    }
                })?;

            if car_upload_response.cid != *cid {
                return Err(backoff::Error::Permanent(anyhow!(
                    "cid mismatch between local pin and web3.storage: got {}, expected {}",
                    car_upload_response.cid,
                    cid
                )));
            }

            tracing::info!("cid {} backed up on web3.storage", cid);

            Ok(cid)
        };

        match retry(
            ExponentialBackoffBuilder::new()
                .with_max_elapsed_time(Some(Duration::from_secs(6_000)))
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
