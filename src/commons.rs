use std::collections::HashMap;

use ethers::types::Address;
use lazy_static::lazy_static;

use crate::utils::get_address_from_str;

pub const HTTP_REQUEST_TIMEOUT: u64 = 5_000;

#[derive(Hash, Eq, PartialEq)]
pub enum SupportedChainId {
    Sepolia = 11155111,
    Goerli = 5,
    Gnosis = 100,
}

impl TryFrom<u32> for SupportedChainId {
    type Error = eyre::Report;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            11155111 => Ok(SupportedChainId::Sepolia),
            5 => Ok(SupportedChainId::Goerli),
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
                    "0x32E0Cea8167B0E5b64196D10352A486Ca4BcedcD",
                    Some("could not get sepolia factory address"),
                ),
                deployment_block: 2_966_080,
            },
        );
        factory_info.insert(
            SupportedChainId::Goerli,
            ContractInfo {
                address: get_address_from_str(
                    "0x9fa71dF5AEa30B488839984EDC8efe57DBc3e8C7",
                    Some("could not get goerli factory address"),
                ),
                deployment_block: 8_470_313,
            },
        );
        factory_info.insert(
            SupportedChainId::Gnosis,
            ContractInfo {
                address: get_address_from_str(
                    "0x0D92C8a527C8b1959Eb2112466148d262685b866",
                    Some("could not get gnosis factory address"),
                ),
                deployment_block: 26_938_324,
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
                    "0x766faa004398d68Ef7f64926525E7ad2933A0f87",
                    Some("could not get sepolia kpi tokens manager address"),
                ),
                deployment_block: 2_966_081,
            },
        );
        kpi_tokens_manager_info.insert(
            SupportedChainId::Goerli,
            ContractInfo {
                address: get_address_from_str(
                    "0xB7B626f643AeDCCD39112A30E4A95c16bA3d05C7",
                    Some("could not get goerli kpi tokens manager address"),
                ),
                deployment_block: 8_470_315,
            },
        );
        kpi_tokens_manager_info.insert(
            SupportedChainId::Gnosis,
            ContractInfo {
                address: get_address_from_str(
                    "0xC29d8922baA9618D63B757Ec2E266c2C9402E2A8",
                    Some("could not get gnosis kpi tokens manager address"),
                ),
                deployment_block: 26_938_327,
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
                    "0xdFFdC76D71971B4c55de059b00F38dDe3d7b49cB",
                    Some("could not get sepolia oracles manager address"),
                ),
                deployment_block: 2_966_082,
            },
        );
        oracles_manager_info.insert(
            SupportedChainId::Goerli,
            ContractInfo {
                address: get_address_from_str(
                    "0xC3afEab48E0A7f2C3809f8Dd9674E526B11754cd",
                    Some("could not get goerli oracles manager address"),
                ),
                deployment_block: 8_470_317,
            },
        );
        oracles_manager_info.insert(
            SupportedChainId::Gnosis,
            ContractInfo {
                address: get_address_from_str(
                    "0x44445F80e99C45b3ca8a6c208a993B31F342b01e",
                    Some("could not get gnosis oracles manager address"),
                ),
                deployment_block: 26_938_329,
            },
        );

        oracles_manager_info
    };
}
