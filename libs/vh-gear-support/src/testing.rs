//! Admission of a gear's GTS documents in an in-memory Types Registry.
//!
//! The registry is seeded with the platform base types VoteHub derives from (Event
//! Broker's topic and event, Resource Group's group and membership, the toolkit plugin
//! and permission bases, License Resolver's resource, Account Management's user), then
//! the gear's documents are published the way the runtime publishes them at start.
//! The mock registry stores what it is given without checking it, so [`admit`] also
//! validates every document with the `gts` crate: a Type Schema against its derivation
//! chain and an Instance against its type.

use std::collections::BTreeSet;
use std::sync::Arc;

use serde_json::Value;
use tokio_util::sync::CancellationToken;
use types_registry_sdk::testing_platform::MockTypesRegistry;
use types_registry_sdk::{PlatformTypesRegistryApi, Publication, PublisherContext};

/// Publishes `documents` as `publisher` on top of the platform base types, together
/// with `extra` documents another VoteHub gear owns (for example the election type
/// that a topic names as its subject type).
///
/// # Errors
/// The registry rejected a document, or a dependency is missing.
pub async fn admit(
    publisher: &str,
    documents: Vec<(::gts::GtsId, Value)>,
    extra: Vec<(::gts::GtsId, Value)>,
) -> anyhow::Result<()> {
    let platform = platform_declarations()?;
    validate(&platform, &extra, &documents)?;
    let registry = Arc::new(MockTypesRegistry::new());
    for (id, text) in platform {
        registry.seed(&id, serde_json::from_str(&text)?);
    }
    for (id, document) in extra {
        registry.seed(id.as_ref(), document);
    }
    let api: &dyn PlatformTypesRegistryApi = registry.as_ref();
    let context = PublisherContext {
        name: publisher.to_owned(),
        version: "0.1.0".parse()?,
    };
    Publication::new(api, context, documents)
        .publish(&CancellationToken::new())
        .await?;
    Ok(())
}

/// Validates each of `documents` against the platform declarations, `extra` and the
/// other documents.
fn validate(
    platform: &[(String, String)],
    extra: &[(::gts::GtsId, Value)],
    documents: &[(::gts::GtsId, Value)],
) -> anyhow::Result<()> {
    let mut ops = ::gts::GtsOps::new(None, None, 0);
    let known = platform
        .iter()
        .map(|(_, text)| serde_json::from_str::<Value>(text))
        .collect::<Result<Vec<_>, _>>()?;
    for document in known
        .iter()
        .chain(extra.iter().map(|(_, d)| d))
        .chain(documents.iter().map(|(_, d)| d))
    {
        let added = ops.add_entity(document, false);
        anyhow::ensure!(added.ok, "{}: not added: {}", added.id, added.error);
    }
    let errors: Vec<String> = documents
        .iter()
        .map(|(id, _)| ops.validate_entity(id.as_ref()))
        .filter(|result| !result.ok)
        .map(|result| format!("{}: {}", result.id, result.error))
        .collect();
    anyhow::ensure!(
        errors.is_empty(),
        "invalid documents:\n{}",
        errors.join("\n")
    );
    Ok(())
}

fn platform_declarations() -> anyhow::Result<Vec<(String, String)>> {
    let mut all = event_broker_sdk::gts_declarations();
    all.extend(resource_group_sdk::gts_declarations());
    all.extend(account_management_sdk::gts_declarations());
    // The toolkit plugin and permission bases and License Resolver's resource type are
    // declared through the process-wide inventory; naming the crate keeps it linked.
    let _ = <license_resolver_sdk::gts::LicenseResourceV1<()> as ::gts::GtsSchema>::TYPE_ID;
    for schema in toolkit_gts::all_inventory_type_schemas()? {
        let Some(id) = schema.get("$id").and_then(Value::as_str) else {
            continue;
        };
        let id = id.strip_prefix("gts://").unwrap_or(id).to_owned();
        if all.iter().all(|(known, _)| *known != id) {
            all.push((id, schema.to_string()));
        }
    }
    Ok(all)
}

/// A PDP that records every `(resource type, action)` it is asked about and permits
/// (or, with [`RecordingPdp::denying`], refuses) without constraints.
#[derive(Debug, Default)]
pub struct RecordingPdp {
    deny: bool,
    asked: std::sync::Mutex<Vec<(String, String)>>,
}

impl RecordingPdp {
    /// A PDP that permits everything.
    #[must_use]
    pub fn permitting() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// A PDP that refuses everything.
    #[must_use]
    pub fn denying() -> Arc<Self> {
        Arc::new(Self {
            deny: true,
            ..Self::default()
        })
    }

    /// The `(resource type, action)` pairs asked so far, in order.
    ///
    /// # Panics
    /// If a previous holder of the lock panicked.
    #[must_use]
    #[allow(
        clippy::unwrap_used,
        reason = "test support: a poisoned lock is a test bug"
    )]
    pub fn asked(&self) -> Vec<(String, String)> {
        self.asked.lock().unwrap().clone()
    }

    /// A [`PolicyEnforcer`](authz_resolver_sdk::PolicyEnforcer) that asks this PDP.
    #[must_use]
    pub fn enforcer(self: &Arc<Self>) -> authz_resolver_sdk::PolicyEnforcer {
        authz_resolver_sdk::PolicyEnforcer::new(
            Arc::clone(self) as Arc<dyn authz_resolver_sdk::AuthZResolverApi>
        )
    }
}

#[async_trait::async_trait]
impl authz_resolver_sdk::AuthZResolverApi for RecordingPdp {
    #[allow(
        clippy::unwrap_used,
        reason = "test support: a poisoned lock is a test bug"
    )]
    async fn evaluate(
        &self,
        _ctx: toolkit_security::PlatformSecurityContext,
        request: authz_resolver_sdk::EvaluationRequest,
    ) -> Result<authz_resolver_sdk::EvaluationResponse, toolkit_canonical_errors::CanonicalError>
    {
        self.asked
            .lock()
            .unwrap()
            .push((request.resource.resource_type, request.action.name));
        Ok(authz_resolver_sdk::EvaluationResponse {
            decision: !self.deny,
            context: authz_resolver_sdk::EvaluationResponseContext::default(),
        })
    }

    async fn evaluate_batch(
        &self,
        _ctx: toolkit_security::PlatformSecurityContext,
        _request: authz_resolver_sdk::EvaluationBatchRequest,
    ) -> Result<authz_resolver_sdk::EvaluationBatchResponse, toolkit_canonical_errors::CanonicalError>
    {
        Err(
            toolkit_canonical_errors::CanonicalError::internal("batch evaluation is not used")
                .create(),
        )
    }
}

/// A signed-in user of a tenant, for service tests.
///
/// # Panics
/// Never: the builder gets every field it needs.
#[must_use]
#[allow(clippy::expect_used, reason = "test support")]
pub fn user_context() -> toolkit_security::SecurityContext {
    toolkit_security::SecurityContext::builder()
        .subject_id(uuid::Uuid::from_u128(0x0001))
        .subject_tenant_id(uuid::Uuid::from_u128(
            0x6e6f_7274_6862_4000_8000_0000_0000_0001,
        ))
        .build()
        .expect("a complete security context")
}

/// Asserts that `files` lists every file under `<manifest_dir>/schemas/`, so no
/// schema is shipped without being published.
///
/// # Panics
/// When a file is missing from the list, or the directory cannot be read.
#[allow(clippy::unwrap_used, reason = "test support")]
pub fn assert_lists_every_file(manifest_dir: &str, files: &[crate::GtsFile]) {
    let root = std::path::Path::new(manifest_dir);
    let mut on_disk = Vec::new();
    for kind in ["types", "instances"] {
        let dir = root.join("schemas").join(kind);
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries {
            let name = entry.unwrap().file_name().into_string().unwrap();
            on_disk.push(format!("schemas/{kind}/{name}"));
        }
    }
    on_disk.sort();
    let mut listed: Vec<String> = files.iter().map(|(path, _)| (*path).to_owned()).collect();
    listed.sort();
    assert_eq!(listed, on_disk, "the published files and schemas/ differ");
}

/// The election type of Election Manager, the subject type of most VoteHub events: an
/// `extra` that [`admit`] needs for another gear's event types.
///
/// # Panics
/// Never for the embedded file (the elections tests check it).
#[must_use]
#[allow(
    clippy::expect_used,
    reason = "test helper over an embedded, tested file"
)]
pub fn election_type() -> Vec<(::gts::GtsId, Value)> {
    crate::documents(&[(
        "schemas/types/gts.vh.votehub.elections.election.v1~.schema.json",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../gears/elections/vh-elections/schemas/types/gts.vh.votehub.elections.election.v1~.schema.json"
        )),
    )])
    .expect("the election type parses")
}

/// The admin resource provider plugin type of `vh-product-admin-sdk`, published by
/// Product Admin: an `extra` that [`admit`] needs for another gear's provider instance.
///
/// # Panics
/// Never for the embedded file (the product-admin tests check it).
#[must_use]
#[allow(
    clippy::expect_used,
    reason = "test helper over an embedded, tested file"
)]
pub fn admin_provider_type() -> Vec<(::gts::GtsId, Value)> {
    crate::documents(&[(
        "schemas/types/gts.cf.toolkit.plugins.plugin.v1~vh.votehub.admin.resource_provider.v1~.schema.json",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../gears/product-admin/vh-product-admin-sdk/schemas/types/gts.cf.toolkit.plugins.plugin.v1~vh.votehub.admin.resource_provider.v1~.schema.json"
        )),
    )])
    .expect("the admin resource provider type parses")
}

/// Asserts that a gear ships the schema of each of its admin resource types and its
/// provider plugin instance for `namespace`.
///
/// # Panics
/// When a type or the instance has no file.
pub fn assert_admin_files(
    files: &[crate::GtsFile],
    namespace: &str,
    types: &[crate::admin::AdminType],
) {
    let names: Vec<&str> = files
        .iter()
        .map(|(path, _)| path.rsplit('/').next().unwrap_or(path))
        .collect();
    for admin_type in types {
        let file = format!("{}.schema.json", admin_type.type_id);
        assert!(
            names.contains(&file.as_str()),
            "no schema file for {}",
            admin_type.type_id
        );
        let schema = files
            .iter()
            .find(|(path, _)| path.ends_with(&file))
            .and_then(|(_, text)| serde_json::from_str::<Value>(text).ok())
            .unwrap_or_default();
        let described: BTreeSet<&str> = schema["properties"]
            .as_object()
            .into_iter()
            .flat_map(|properties| properties.keys().map(String::as_str))
            .filter(|name| !["id", "owner_tenant_id"].contains(name))
            .collect();
        assert_eq!(
            described,
            fields(admin_type),
            "the schema of {}",
            admin_type.type_id
        );
    }
    let instance = format!(
        "{}.json",
        vh_product_admin_sdk::gts::provider_instance(namespace)
    );
    assert!(
        names.contains(&instance.as_str()),
        "no provider instance {instance}"
    );
}

fn fields(of: &crate::admin::AdminType) -> BTreeSet<&'static str> {
    of.fields.iter().chain(of.details).copied().collect()
}

/// Asserts that a record shows nothing but the fields of its admin resource type.
///
/// # Panics
/// If it shows another field.
pub fn assert_shows_only_its_fields(
    of: &crate::admin::AdminType,
    item: &vh_product_admin_sdk::models::AdminItem,
) {
    let known = fields(of);
    for name in item
        .data
        .as_object()
        .into_iter()
        .flat_map(|data| data.keys())
    {
        assert!(known.contains(name.as_str()), "{} shows {name}", of.type_id);
    }
}

/// An edit by a product administrator of `version`, with `key` as its idempotency key.
#[must_use]
pub fn admin_edit(
    version: u64,
    key: u128,
    patch: Value,
) -> vh_product_admin_sdk::models::AdminUpdate {
    vh_product_admin_sdk::models::AdminUpdate {
        patch,
        reason: "asked for by the customer".to_owned(),
        version,
        idempotency_key: uuid::Uuid::from_u128(key),
    }
}
