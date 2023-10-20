use std::{collections::HashMap, path::Path};

use anyhow::Context;
use ethers::types::Address;
use serde::{Deserialize, Serialize};

pub const HTTP_REQUEST_TIMEOUT: u64 = 30_000;

#[derive(Debug, Serialize, Deserialize)]
pub struct ContractConfig {
    pub address: Address,
    pub deployment_block: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ChainConfig {
    pub rpc_endpoint: String,
    pub logs_blocks_range: Option<u64>,
    pub logs_polling_interval_seconds: Option<u64>,
    pub factory: ContractConfig,
    pub kpi_tokens_manager: ContractConfig,
    pub oracles_manager: ContractConfig,
}

#[derive(Default, Debug, Serialize, Deserialize)]
pub struct Config {
    pub ipfs_api_endpoint: String,
    pub db_connection_string: String,
    pub web3_storage_api_key: Option<String>,
    pub dev_mode: Option<bool>,
    pub chain_configs: HashMap<u64, ChainConfig>,
}

pub fn get_config(alt_path: Option<String>) -> anyhow::Result<Config> {
    let default_path = confy::get_configuration_file_path("", "carrot-ipfs-pinner")
        .context("could not get default config path for platform")?
        .to_string_lossy()
        .to_string();
    let raw_path = alt_path.unwrap_or(default_path);
    let path = Path::new(raw_path.as_str())
        .canonicalize()
        .context(format!("could not canonicalize config path {raw_path}"))?
        .to_string_lossy()
        .to_string();

    tracing::info!("using path {} to read config", path);
    confy::load_path::<Config>(path).context("could not read contracts config")
}
