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
use static_authz_plugin as _;
use static_tr_plugin as _;
use tenant_resolver as _;
