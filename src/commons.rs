use std::{collections::HashMap, time::Duration};

use ethers::types::Address;
use serde::{Deserialize, Serialize};

pub const HTTP_TIMEOUT: Duration = Duration::from_secs(30);
pub const STORE_CID_IPFS_MAX_ELAPSED_TIME: Duration = Duration::from_secs(6_000);

#[derive(Debug, Serialize, Deserialize)]
pub struct ContractConfig {
    pub address: Address,
    pub deployment_block: u64,
}

#[derive(Default, Debug, Serialize, Deserialize)]
pub struct DataManagerConfig {
    pub endpoint: String,
    pub api_key: String,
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
    pub db_connection_string: String,
    pub data_cnd_endpoint: String,
    pub data_manager: DataManagerConfig,
    pub dev_mode: Option<bool>,
    pub chain_configs: HashMap<u64, ChainConfig>,
}
