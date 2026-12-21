//! The gear that publishes and registers the multiple choice method.

use std::sync::Arc;

use async_trait::async_trait;
use toolkit::client_hub::ClientScope;
use toolkit::gts_publication::GtsPublicationInputs;
use toolkit::{Gear, GearCtx};
use vh_methods_sdk::VotingMethodV1;

use crate::method::{METHOD_TYPE, MultipleChoice};

/// Publishes the method's plugin instance before any `init`, then registers the
/// method in the `ClientHub` under the scope of that instance, where Election Manager,
/// Ballot Box and Results Engine resolve it.
#[toolkit::gear(name = "method-multiple", gts_publication(entities = crate::gear::documents))]
#[derive(Default)]
pub struct MethodMultiple;

/// The `entities` function of `gts_publication(..)`: the plugin instance.
///
/// # Errors
/// The method type is not a valid GTS identifier (caught by the unit tests).
pub fn documents(
    _inputs: &GtsPublicationInputs<'_>,
) -> anyhow::Result<Vec<(::gts::GtsId, serde_json::Value)>> {
    Ok(vec![vh_methods_sdk::publication(&MultipleChoice)?])
}

#[async_trait]
impl Gear for MethodMultiple {
    async fn init(&self, ctx: &GearCtx) -> anyhow::Result<()> {
        let method: Arc<dyn VotingMethodV1> = Arc::new(MultipleChoice);
        ctx.client_hub()
            .register_scoped::<dyn VotingMethodV1>(ClientScope::gts_id(METHOD_TYPE), method);
        tracing::info!("method-multiple registered");
        Ok(())
    }
}

#[cfg(test)]
#[path = "gear_tests.rs"]
mod gear_tests;
