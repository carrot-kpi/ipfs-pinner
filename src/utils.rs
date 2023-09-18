use std::sync::Arc;

use anyhow::{anyhow, Context};
use ethers::providers::{Middleware, Provider, Ws};

pub async fn get_ws_provider(
    url: String,
    expected_chain_id: u64,
) -> anyhow::Result<Arc<Provider<Ws>>> {
    let provider = Arc::new(
        Provider::<Ws>::connect_with_reconnects(url, usize::MAX)
            .await
            .context(format!(
                "could not get ws provider for chain {expected_chain_id}"
            ))?,
    );

    let chain_id_from_provider = provider.get_chainid().await.context(format!(
        "could not get chain id from provider for chain {expected_chain_id}"
    ))?;

    if chain_id_from_provider.as_u64() != expected_chain_id {
        Err(anyhow!("chain id mismatch, provider gave {chain_id_from_provider} while {expected_chain_id} was expected"))
    } else {
        Ok(provider)
    }
}
