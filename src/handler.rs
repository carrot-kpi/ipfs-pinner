use super::contracts::{
    factory::FactoryEvents, kpi_token::KPIToken, templates_manager::TemplatesManagerEvents,
};
use ethers::{
    abi::RawLog,
    contract::EthLogDecode,
    providers::{Provider, Ws},
    types::Log,
};
use eyre::{eyre, WrapErr};
use serde::Deserialize;
use std::sync::Arc;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct IPFSPinResponse {
    pins: Vec<String>,
}

pub async fn cid_from_log(log: Log, provider: Arc<Provider<Ws>>) -> eyre::Result<String> {
    let raw_log = RawLog {
        topics: log.topics,
        data: log.data.to_vec(),
    };
    let cid_from_factory_event = match FactoryEvents::decode_log(&raw_log) {
        Ok(FactoryEvents::CreateTokenFilter(data)) => {
            let token = KPIToken::new(data.token, provider.clone());
            let description = token.description().call().await.wrap_err(format!(
                "could not get description cid for token {}",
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
            _ => Err(eyre!("could not decode event")),
        },
    }
    .wrap_err("an unexpected event was passed, bailing")?;

    Ok(cid)
}

pub async fn pin_cids(
    cids: Vec<String>,
    ipfs_api_client: surf::Client,
) -> eyre::Result<Vec<String>> {
    if cids.len() == 0 {
        return Ok(vec![]);
    }

    let query = cids
        .iter()
        .map(|cid| format!("arg={cid}"))
        .collect::<Vec<String>>()
        .join("&");
    let IPFSPinResponse { pins } = match ipfs_api_client
        .post(format!("/api/v0/pin/add?{query}"))
        .recv_json()
        .await
    {
        Err(err) => {
            return Err(eyre!(format!(
                "could not perform pin request: {}",
                err.to_string()
            )))
        }
        Ok(builder) => builder,
    };

    Ok(pins)
}
