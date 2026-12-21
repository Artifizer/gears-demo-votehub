//! The gear that publishes and registers the single choice method.

use std::sync::Arc;

use async_trait::async_trait;
use toolkit::client_hub::ClientScope;
use toolkit::gts_publication::GtsPublicationInputs;
use toolkit::{Gear, GearCtx};
use vh_methods_sdk::VotingMethodV1;

use crate::method::{METHOD_TYPE, SingleChoice};

/// Publishes the method's plugin instance before any `init`, then registers the
/// method in the `ClientHub` under the scope of that instance, where Election Manager,
/// Ballot Box and Results Engine resolve it.
#[toolkit::gear(name = "method-single", gts_publication(entities = crate::gear::documents))]
#[derive(Default)]
pub struct MethodSingle;

/// The `entities` function of `gts_publication(..)`: the plugin instance.
///
/// # Errors
/// The method type is not a valid GTS identifier (caught by the unit tests).
pub fn documents(
    _inputs: &GtsPublicationInputs<'_>,
) -> anyhow::Result<Vec<(::gts::GtsId, serde_json::Value)>> {
    Ok(vec![vh_methods_sdk::publication(&SingleChoice)?])
}

#[async_trait]
impl Gear for MethodSingle {
    async fn init(&self, ctx: &GearCtx) -> anyhow::Result<()> {
        let method: Arc<dyn VotingMethodV1> = Arc::new(SingleChoice);
        ctx.client_hub()
            .register_scoped::<dyn VotingMethodV1>(ClientScope::gts_id(METHOD_TYPE), method);
        tracing::info!("method-single registered");
        Ok(())
    }
}

#[cfg(test)]
#[path = "gear_tests.rs"]
mod gear_tests;
