use std::collections::HashMap;

use ethers::types::Address;
use lazy_static::lazy_static;

use crate::utils::get_address_from_str;

pub const HTTP_REQUEST_TIMEOUT: u64 = 5_000;

#[derive(Hash, Eq, PartialEq)]
pub enum SupportedChainId {
    Sepolia = 11155111,
    ArbitrumGoerli = 421613,
    Gnosis = 100,
}

impl TryFrom<u32> for SupportedChainId {
    type Error = eyre::Report;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            11155111 => Ok(SupportedChainId::Sepolia),
            421613 => Ok(SupportedChainId::ArbitrumGoerli),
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
                    "0x711524b033FBB213CA71e3d4e09b4792A2299FEF",
                    Some("could not get sepolia factory address"),
                ),
                deployment_block: 3_090_941,
            },
        );
        factory_info.insert(
            SupportedChainId::ArbitrumGoerli,
            ContractInfo {
                address: get_address_from_str(
                    "0xB6044f769f519a634A5150645484b18d0C031ae8",
                    Some("could not get arbitrum goerli factory address"),
                ),
                deployment_block: 18_916_887,
            },
        );
        factory_info.insert(
            SupportedChainId::Gnosis,
            ContractInfo {
                address: get_address_from_str(
                    "0x8F140C6473ab59adCe2a294EdE8d6aB485CfCb8c",
                    Some("could not get gnosis factory address"),
                ),
                deployment_block: 26_944_572,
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
                    "0x6e787295f8FC487776DE28A4f8a7a21fBd341069",
                    Some("could not get sepolia kpi tokens manager address"),
                ),
                deployment_block: 3_090_942,
            },
        );
        kpi_tokens_manager_info.insert(
            SupportedChainId::ArbitrumGoerli,
            ContractInfo {
                address: get_address_from_str(
                    "0xe37AA274d1bb3815b63cd13064dE443423F74316",
                    Some("could not get arbitrum goerli kpi tokens manager address"),
                ),
                deployment_block: 18_916_889,
            },
        );
        kpi_tokens_manager_info.insert(
            SupportedChainId::Gnosis,
            ContractInfo {
                address: get_address_from_str(
                    "0x613e4da8b515D11908b1024189564674CA376615",
                    Some("could not get gnosis kpi tokens manager address"),
                ),
                deployment_block: 26_944_574,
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
                    "0xB65Bd5941e8bF11d7F0eF098BFd08CDD30841797",
                    Some("could not get sepolia oracles manager address"),
                ),
                deployment_block: 3_090_943,
            },
        );
        oracles_manager_info.insert(
            SupportedChainId::ArbitrumGoerli,
            ContractInfo {
                address: get_address_from_str(
                    "0xEc0B101CDC03ae65F78cF5477F2b9e0FaB9f2b28",
                    Some("could not get arbitrum goerli oracles manager address"),
                ),
                deployment_block: 18_916_898,
            },
        );
        oracles_manager_info.insert(
            SupportedChainId::Gnosis,
            ContractInfo {
                address: get_address_from_str(
                    "0x61FBb8D6Eb96482a89B6b3aE7af4c391f8A86cB3",
                    Some("could not get gnosis oracles manager address"),
                ),
                deployment_block: 26_944_575,
            },
        );

        oracles_manager_info
    };
}
