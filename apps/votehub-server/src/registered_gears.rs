//! Links every gear of the embedded server so that its `inventory` registration runs.
//!
//! Keep this list, the dependencies in `Cargo.toml` and the `gears` lists in
//! `Gears.toml` in step: a gear that is not linked here is not started, whatever the
//! configuration says.

// Platform: edge, discovery, transport, GTS.
use api_gateway as _;
use grpc_hub as _;
use service_discovery as _;
use types_registry as _;

// Platform: identity and access. The static plugins are the phase-0 stand-ins; the
// OIDC AuthN plugin (Keycloak), Account Management and RBAC replace them in phase 6
// (ADR-0002, ADR-0004).
use authn_resolver as _;
use authz_resolver as _;
use static_authn_plugin as _;
use tenant_resolver as _;

// Platform: identity and access beyond the phase-0 stand-ins (PLAN phase 4). Account
// Management and the Keycloak IdP plugin own tenants and users; Resource Group holds
// user groups and election collections; the TR AuthZ plugin is the interim PDP
// (ADR-0004) until RBAC ships.
use account_management as _;
use keycloak_idp_plugin as _;
use oidc_authn_plugin as _;
use resource_group as _;
use static_idp_plugin as _;

// Platform: events, coordination, outbound calls (ADR-0014, ADR-0016). Cluster with
// its standalone plugin is required by Event Broker and OAGW on a database.
use cluster as _;
use credstore as _;
use event_broker as _;
use standalone_cluster_plugin as _;
use static_credstore_plugin as _;

// Platform: licensing and quotas (ADR-0007). License Enforcement is the License
// Resolver's backend plugin; the static license plugin stays out (ADR-0007 fallback).
use le_default_evaluator as _;
use le_issue_admission_plugin as _;
use license_enforcement as _;
use license_resolver as _;
use quota_enforcement as _;
use quota_enforcement_engine_most_restrictive as _;
use quota_enforcement_storage_plugin as _;
use quota_resolver as _;

// VoteHub gears (docs/arch/gears.md §2). Access, Licensing and Onboarding are live from
// phase 6; each of the others answers 501 after its PEP call until phase 7.
use vh_access as _;
use vh_ballot_box as _;
use vh_elections as _;
use vh_licensing as _;
use vh_method_multiple as _;
use vh_method_rating as _;
use vh_method_single as _;
use vh_notifications as _;
use vh_onboarding as _;
use vh_product_admin as _;
use vh_results as _;
