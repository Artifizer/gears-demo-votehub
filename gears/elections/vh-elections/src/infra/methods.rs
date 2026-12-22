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
    fn plugin(&self, method_type: &str) -> Option<Arc<dyn VotingMethodV1>> {
        self.0
            .get_scoped::<dyn VotingMethodV1>(&ClientScope::gts_id(method_type))
            .ok()
    }
}

impl Methods for HubMethods {
    fn known(&self, method_type: &str) -> bool {
        self.plugin(method_type).is_some()
    }

    fn check(&self, method_type: &str, config: &Value, options: &[Uuid]) -> Result<(), String> {
        self.plugin(method_type)
            .ok_or_else(|| "no voting method with this id is installed".to_owned())?
            .validate_config(config, options)
            .map_err(|err| err.to_string())
    }
}
