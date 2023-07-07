use std::{collections::HashMap, path::Path};

use ethers::types::Address;
use eyre::WrapErr;
use serde::{Deserialize, Serialize};

pub const HTTP_REQUEST_TIMEOUT: u64 = 30_000;

#[derive(Debug, Serialize, Deserialize)]
pub struct ContractConfig {
    pub address: Address,
    pub deployment_block: u32,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ChainConfig {
    pub ws_rpc_endpoint: String,
    pub factory: ContractConfig,
    pub kpi_tokens_manager: ContractConfig,
    pub oracles_manager: ContractConfig,
}

#[derive(Default, Debug, Serialize, Deserialize)]
pub struct Config {
    pub ipfs_api_endpoint: String,
    pub chain_configs: HashMap<u32, ChainConfig>,
}

pub fn get_config(alt_path: Option<String>) -> eyre::Result<Config> {
    let path = Path::new(
        alt_path
            .unwrap_or(
                confy::get_configuration_file_path("carrot-ipfs-pinner", "config")
                    .wrap_err("could not get default config path for platform")?
                    .to_string_lossy()
                    .to_string(),
            )
            .as_str(),
    )
    .canonicalize()
    .wrap_err("could not canonicalize config path")?
    .to_string_lossy()
    .to_string();

    tracing::info!("using path {path} to read config");
    confy::load_path::<Config>(path).wrap_err("could not read contracts config")
}
