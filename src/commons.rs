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
                    "0x44bBb970E534bCE4B42C5a34b15d5B049704417A",
                    Some("could not get sepolia factory address"),
                ),
                deployment_block: 3_784_913,
            },
        );
        factory_info.insert(
            SupportedChainId::ScrollTestnet,
            ContractInfo {
                address: get_address_from_str(
                    "0xDDD3e99f11488290Ff07BAe128Bd6D23362f2455",
                    Some("could not get scroll testnet factory address"),
                ),
                deployment_block: 3_398_468,
            },
        );
        factory_info.insert(
            SupportedChainId::Gnosis,
            ContractInfo {
                address: get_address_from_str(
                    "0xD503Bdcc3Cd38D3cEaBa1efA43EFCc03b7Fb1CbA",
                    Some("could not get gnosis factory address"),
                ),
                deployment_block: 28_680_516,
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
                    "0xA4537024597F8B9243AbE105D0Cb297Ea2562ef1",
                    Some("could not get sepolia kpi tokens manager address"),
                ),
                deployment_block: 3_784_915,
            },
        );
        kpi_tokens_manager_info.insert(
            SupportedChainId::ScrollTestnet,
            ContractInfo {
                address: get_address_from_str(
                    "0xe0D8CcAa64e8C88DD97f442109d591A7e4F57244",
                    Some("could not get scroll testnet kpi tokens manager address"),
                ),
                deployment_block: 3_398_470,
            },
        );
        kpi_tokens_manager_info.insert(
            SupportedChainId::Gnosis,
            ContractInfo {
                address: get_address_from_str(
                    "0xCd85e0690f85A52D260273E5B51336D1151F2832",
                    Some("could not get gnosis kpi tokens manager address"),
                ),
                deployment_block: 28_680_518,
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
                    "0x940d1D2F5c5724a37593D323bFde54F81D6f11C0",
                    Some("could not get sepolia oracles manager address"),
                ),
                deployment_block: 3_784_917,
            },
        );
        oracles_manager_info.insert(
            SupportedChainId::ScrollTestnet,
            ContractInfo {
                address: get_address_from_str(
                    "0x8d98758EfF88Dc944035B0618a8412C400E71C72",
                    Some("could not get scroll testnet oracles manager address"),
                ),
                deployment_block: 3_398_473,
            },
        );
        oracles_manager_info.insert(
            SupportedChainId::Gnosis,
            ContractInfo {
                address: get_address_from_str(
                    "0xc9E426B468d334AF6208ef9b3bA5f599d1417c6e",
                    Some("could not get gnosis oracles manager address"),
                ),
                deployment_block: 28_680_520,
            },
        );

        oracles_manager_info
    };
}
