use std::collections::HashMap;

use ethers::types::Address;
use lazy_static::lazy_static;

use crate::utils::get_address_from_str;

pub const HTTP_REQUEST_TIMEOUT: u64 = 5_000;

#[derive(Hash, Eq, PartialEq)]
pub enum SupportedChainId {
    Sepolia = 11155111,
    ScrollTestnet = 534353,
    Gnosis = 100,
}

impl TryFrom<u32> for SupportedChainId {
    type Error = eyre::Report;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            11155111 => Ok(SupportedChainId::Sepolia),
            534353 => Ok(SupportedChainId::ScrollTestnet),
            100 => Ok(SupportedChainId::Gnosis),
            _ => Err(eyre::eyre!(format!(
                "cannot convert {} to supported chain id",
                value
            ))),
        }
    }
}

pub struct ContractInfo {
    pub address: Address,
    pub deployment_block: u32,
}

lazy_static! {
    pub static ref FACTORY_INFO: HashMap<SupportedChainId, ContractInfo> = {
        let mut factory_info = HashMap::new();

        factory_info.insert(
            SupportedChainId::Sepolia,
            ContractInfo {
                address: get_address_from_str(
                    "0x38A9B2a80332e9eAA42b6e69Cb829c6264225DCf",
                    Some("could not get sepolia factory address"),
                ),
                deployment_block: 3_537_384,
            },
        );
        factory_info.insert(
            SupportedChainId::ScrollTestnet,
            ContractInfo {
                address: get_address_from_str(
                    "0x64a0745EF9d3772d9739D9350873eD3703bE45eC",
                    Some("could not get scroll testnet factory address"),
                ),
                deployment_block: 2_336_768,
            },
        );
        factory_info.insert(
            SupportedChainId::Gnosis,
            ContractInfo {
                address: get_address_from_str(
                    "0x2C9c7E6d05a98f771C22819C80D70827d2d9eBAF",
                    Some("could not get gnosis factory address"),
                ),
                deployment_block: 28_073_260,
            },
        );

        factory_info
    };
    pub static ref KPI_TOKENS_MANAGER_INFO: HashMap<SupportedChainId, ContractInfo> = {
        let mut kpi_tokens_manager_info = HashMap::new();

        kpi_tokens_manager_info.insert(
            SupportedChainId::Sepolia,
            ContractInfo {
                address: get_address_from_str(
                    "0x07e6527504Fc12b810F30b510D4A900D26a116bE",
                    Some("could not get sepolia kpi tokens manager address"),
                ),
                deployment_block: 3_537_385,
            },
        );
        kpi_tokens_manager_info.insert(
            SupportedChainId::ScrollTestnet,
            ContractInfo {
                address: get_address_from_str(
                    "0xD4AC4AaFb81eC774E49AA755A66EfCe4574D6276",
                    Some("could not get scroll testnet kpi tokens manager address"),
                ),
                deployment_block: 2_336_771,
            },
        );
        kpi_tokens_manager_info.insert(
            SupportedChainId::Gnosis,
            ContractInfo {
                address: get_address_from_str(
                    "0xfE0CFcbCb1746054c342aC975278CFb5D6afa33F",
                    Some("could not get gnosis kpi tokens manager address"),
                ),
                deployment_block: 28_073_263,
            },
        );

        kpi_tokens_manager_info
    };
    pub static ref ORACLES_MANAGER_INFO: HashMap<SupportedChainId, ContractInfo> = {
        let mut oracles_manager_info = HashMap::new();

        oracles_manager_info.insert(
            SupportedChainId::Sepolia,
            ContractInfo {
                address: get_address_from_str(
                    "0x75eA380734e44f761c55bb428AB33Ed793544F14",
                    Some("could not get sepolia oracles manager address"),
                ),
                deployment_block: 3_537_386,
            },
        );
        oracles_manager_info.insert(
            SupportedChainId::ScrollTestnet,
            ContractInfo {
                address: get_address_from_str(
                    "0xD3Fe5d463dD1fd943CCC2271F2ea980B898B5DA3",
                    Some("could not get scroll testnet oracles manager address"),
                ),
                deployment_block: 2_336_774,
            },
        );
        oracles_manager_info.insert(
            SupportedChainId::Gnosis,
            ContractInfo {
                address: get_address_from_str(
                    "0x928d003c0D4e75fb08F4A90E46963c34514E6C42",
                    Some("could not get gnosis oracles manager address"),
                ),
                deployment_block: 28_073_264,
            },
        );

        oracles_manager_info
    };
}
