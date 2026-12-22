//! [`Methods`] on the voting method plugins registered in the `ClientHub`.

use std::sync::Arc;

use serde_json::Value;
use toolkit::client_hub::{ClientHub, ClientScope};
use uuid::Uuid;
use vh_methods_sdk::VotingMethodV1;

use crate::domain::ports::Methods;

/// The plugins of this process, looked up by the instance id a question names.
pub struct HubMethods(pub Arc<ClientHub>);

impl HubMethods {
    fn plugin(&self, method_type: &str) -> Result<Arc<dyn VotingMethodV1>, String> {
        self.0
            .get_scoped::<dyn VotingMethodV1>(&ClientScope::gts_id(method_type))
            .map_err(|_| format!("no plugin serves {method_type}"))
    }
}

impl Methods for HubMethods {
    fn count(
        &self,
        method_type: &str,
        config: &Value,
        options: &[Uuid],
        choices: &[Value],
    ) -> Result<Value, String> {
        self.plugin(method_type)?
            .count(config, options, choices)
            .map_err(|err| err.to_string())
    }

    fn merge(&self, method_type: &str, left: &Value, right: &Value) -> Result<Value, String> {
        self.plugin(method_type)?
            .merge(left, right)
            .map_err(|err| err.to_string())
    }
}
