//! The decision: the caller's assignments, narrowed by the role matrix, turned into the
//! tenants the caller may act in (docs/arch/authorization.md §3).
//!
//! * An assignment applies at its tenant and below it, down to self-managed tenants
//!   (VH-ROLE-002, VH-AZ-002). Product roles and the platform operator cross barriers,
//!   and only the root tenant can hold them (VH-ROLE-004). Whether barriers apply is the
//!   role's property: the request's `barrier_mode` cannot widen it.
//! * An assignment outside the caller's own account is ignored: a user belongs to one
//!   organization (VH-ORG-008).
//! * A user hears the events of a topic by type: what a role may hear in the tenants where
//!   it applies, and what is addressed to the user anywhere in their organization.
//! * No assignment, or a failed dependency, never permits.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use authz_resolver_sdk::{
    AuthZResolverError, Constraint, DenyReason, EqPredicate, EvaluationRequest, EvaluationResponse,
    EvaluationResponseContext, InPredicate, Predicate, TenantMode,
};
use toolkit_macros::domain_model;
use toolkit_security::pep_properties::{OWNER_ID, OWNER_TENANT_ID, RESOURCE_ID};
use uuid::Uuid;
use vh_access_sdk::models::Role;

use super::policy::{
    Audience, Grantee, TENANT, USER, audience_of, is_event_type, permits, permits_any_user,
};
use super::ports::{AssignmentStore, Directory, PortError};

/// Account Management's in-process identity for its background work (cascades of a
/// tenant deletion). `subject_type` is not mapped from tokens, so only code in this
/// process can present it.
const AM_SYSTEM: (&str, Uuid) = (
    "am.system",
    Uuid::from_u128(0x0000_0000_0000_cf01_0000_616d_7379_7374),
);

/// The property of a consume scope that Event Broker compares with an event's type.
const EVENT_TYPE: &str = "event_type";

/// A role held at a tenant.
#[domain_model]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Held {
    /// What is held.
    pub grantee: Grantee,
    /// Where.
    pub tenant_id: Uuid,
}

/// Decides access from the stored and the configured assignments.
#[domain_model]
pub struct DecisionPoint {
    store: Arc<dyn AssignmentStore>,
    directory: Arc<dyn Directory>,
    bootstrap: BTreeMap<Uuid, Vec<Held>>,
}

impl DecisionPoint {
    /// A decision point over the stored assignments and the `bootstrap` ones, given as
    /// (subject, role).
    #[must_use]
    pub fn new(
        store: Arc<dyn AssignmentStore>,
        directory: Arc<dyn Directory>,
        bootstrap: impl IntoIterator<Item = (Uuid, Held)>,
    ) -> Self {
        let mut by_subject: BTreeMap<Uuid, Vec<Held>> = BTreeMap::new();
        for (subject, held) in bootstrap {
            by_subject.entry(subject).or_default().push(held);
        }
        Self {
            store,
            directory,
            bootstrap: by_subject,
        }
    }

    /// The roles in effect for a user of `home`: configured, assigned to the user or to
    /// a group the user belongs to.
    ///
    /// # Errors
    /// A dependency failed.
    pub async fn held(&self, user_id: Uuid, home: Uuid) -> Result<Vec<Held>, PortError> {
        let mut held = self.bootstrap.get(&user_id).cloned().unwrap_or_default();
        let groups: Vec<Uuid> = self
            .directory
            .groups_of(user_id)
            .await?
            .into_iter()
            .map(|group| group.id)
            .collect();
        let account = self.directory.account_of(home).await?;
        for assignment in self.store.held_by(user_id, &groups).await? {
            let entry = Held {
                grantee: Grantee::Role(assignment.role),
                tenant_id: assignment.tenant_id,
            };
            if !assignment.role.is_product()
                && !held.contains(&entry)
                && self.directory.account_of(assignment.tenant_id).await? == account
            {
                held.push(entry);
            }
        }
        self.keep_product_roles_at_root(held).await
    }

    /// Product roles and the platform operator count only at the root tenant.
    async fn keep_product_roles_at_root(&self, held: Vec<Held>) -> Result<Vec<Held>, PortError> {
        if held.iter().all(|h| !h.grantee.crosses_barriers()) {
            return Ok(held);
        }
        let root = self.directory.root().await?;
        Ok(held
            .into_iter()
            .filter(|h| !h.grantee.crosses_barriers() || h.tenant_id == root)
            .collect())
    }

    /// The tenants where a role applies, parents first.
    ///
    /// # Errors
    /// A dependency failed.
    pub async fn reach(&self, held: Held) -> Result<Vec<Uuid>, PortError> {
        self.directory
            .subtree(held.tenant_id, held.grantee.crosses_barriers())
            .await
    }

    /// Tenant roles in effect per tenant for a user of `home`.
    ///
    /// # Errors
    /// A dependency failed.
    pub async fn roles_by_tenant(
        &self,
        user_id: Uuid,
        home: Uuid,
    ) -> Result<Vec<(Uuid, BTreeSet<Role>)>, PortError> {
        let mut roles: Vec<(Uuid, BTreeSet<Role>)> = vec![(home, BTreeSet::new())];
        for held in self.held(user_id, home).await? {
            let Grantee::Role(role) = held.grantee else {
                continue;
            };
            // A product role is a role of the root tenant, not of every organization.
            let tenants = if role.is_product() {
                vec![held.tenant_id]
            } else {
                self.reach(held).await?
            };
            for tenant in tenants {
                match roles.iter_mut().find(|(id, _)| *id == tenant) {
                    Some((_, at)) => {
                        at.insert(role);
                    }
                    None => roles.push((tenant, BTreeSet::from([role]))),
                }
            }
        }
        Ok(roles)
    }

    /// Answers a PEP request.
    ///
    /// # Errors
    /// `ServiceUnavailable` when a dependency failed: the PEP refuses the call.
    pub async fn evaluate(
        &self,
        request: &EvaluationRequest,
    ) -> Result<EvaluationResponse, AuthZResolverError> {
        self.decide(request).await.map_err(|err| {
            tracing::warn!(error = %err, "access decision failed");
            AuthZResolverError::ServiceUnavailable(format!("access decision: {err}"))
        })
    }

    async fn decide(&self, request: &EvaluationRequest) -> Result<EvaluationResponse, PortError> {
        let resource_type = request.resource.resource_type.as_str();
        let action = request.action.name.as_str();
        let subject = &request.subject;

        let mut tenants = BTreeSet::new();
        if subject.subject_type.as_deref() == Some(AM_SYSTEM.0) && subject.id == AM_SYSTEM.1 {
            if permits(Grantee::PlatformOperator, resource_type, action) {
                let root = self.directory.root().await?;
                tenants.extend(self.directory.subtree(root, true).await?);
            }
        } else {
            let home = uuid_property(&subject.properties, "tenant_id").filter(|id| !id.is_nil());
            let Some(home) = home else {
                return Ok(deny(DenyReason::INVALID_REQUEST));
            };
            if permits_any_user(resource_type, action) {
                tenants.insert(home);
            }
            let all_held = self.held(subject.id, home).await?;
            for held in &all_held {
                if permits(held.grantee, resource_type, action) {
                    tenants.extend(self.reach(*held).await?);
                }
            }
            let audience = audience_of(resource_type);
            if action == "consume" && tenants.is_empty() && !audience.is_empty() {
                return self.subscription(request, home, &all_held, audience).await;
            }
        }
        // The Event Broker asks for an event type in the caller's own tenant and names the
        // event's tenant as the owner. The owner must be within reach, not in the context.
        let is_publishing = action == "produce" && is_event_type(resource_type);
        if !(is_publishing && request.resource.properties.contains_key(OWNER_TENANT_ID)) {
            self.narrow_to_context(request, &mut tenants).await?;
        }
        Ok(respond(request, &tenants))
    }

    /// What a user hears of a topic: one constraint per event type, so that Event Broker
    /// itself holds back the rest.
    async fn subscription(
        &self,
        request: &EvaluationRequest,
        home: Uuid,
        held: &[Held],
        audience: &[Audience],
    ) -> Result<EvaluationResponse, PortError> {
        let mut constraints = Vec::new();
        for of_type in audience {
            let mut tenants = BTreeSet::new();
            let (event_type, addressed_to) = match *of_type {
                Audience::Role(event_type) => {
                    for held in held {
                        if permits(held.grantee, event_type, "consume") {
                            tenants.extend(self.reach(*held).await?);
                        }
                    }
                    (event_type, None)
                }
                Audience::Recipient(event_type) => {
                    let account = self.directory.account_of(home).await?;
                    tenants.extend(self.directory.subtree(account, false).await?);
                    (event_type, Some(request.subject.id))
                }
            };
            self.narrow_to_context(request, &mut tenants).await?;
            if tenants.is_empty() {
                continue;
            }
            let mut predicates = vec![
                Predicate::In(InPredicate::new(OWNER_TENANT_ID, tenants)),
                Predicate::Eq(EqPredicate::new(EVENT_TYPE, event_type)),
            ];
            if let Some(user) = addressed_to {
                predicates.push(Predicate::Eq(EqPredicate::new(OWNER_ID, user)));
            }
            constraints.push(Constraint { predicates });
        }
        // Without these properties the broker could not tell the types apart.
        let supported = &request.context.supported_properties;
        let is_enforceable = [OWNER_TENANT_ID, OWNER_ID, EVENT_TYPE]
            .iter()
            .all(|property| supported.iter().any(|name| name == property));
        if constraints.is_empty() || !is_enforceable {
            return Ok(deny(DenyReason::INSUFFICIENT_PERMISSIONS));
        }
        Ok(permit(constraints))
    }

    /// Keeps the tenants inside the request's tenant context (a root and its subtree).
    async fn narrow_to_context(
        &self,
        request: &EvaluationRequest,
        tenants: &mut BTreeSet<Uuid>,
    ) -> Result<(), PortError> {
        let Some(context) = &request.context.tenant_context else {
            return Ok(());
        };
        let Some(root) = context.root_id else {
            return Ok(());
        };
        if context.mode == TenantMode::RootOnly {
            tenants.retain(|id| *id == root);
        } else {
            let inside = self.directory.subtree(root, true).await?;
            tenants.retain(|id| inside.contains(id));
        }
        Ok(())
    }
}

/// Account Management filters tenants by their own id, and what it stores about a tenant
/// (the identity provider's metadata, read for every user operation) by the owner tenant.
fn is_keyed_by_tenant(resource_type: &str) -> bool {
    [TENANT, USER].contains(&resource_type)
}

/// Event Broker names the root of the subtree a consumer reads as the owner; the events
/// belong to any tenant of it (DESIGN §11).
fn is_consuming_subtree(request: &EvaluationRequest) -> bool {
    let context = request.context.tenant_context.as_ref();
    request.action.name == "consume" && context.is_some_and(|c| c.mode == TenantMode::Subtree)
}

fn respond(request: &EvaluationRequest, tenants: &BTreeSet<Uuid>) -> EvaluationResponse {
    let resource = &request.resource;
    let owner = match resource.properties.get(OWNER_TENANT_ID) {
        None => None,
        Some(_) => match uuid_property(&resource.properties, OWNER_TENANT_ID) {
            Some(owner) if tenants.contains(&owner) => Some(owner),
            // Not permitted there, or malformed: it must not widen to every tenant.
            _ => return deny(DenyReason::INSUFFICIENT_PERMISSIONS),
        },
    };
    if tenants.is_empty() {
        return deny(DenyReason::INSUFFICIENT_PERMISSIONS);
    }
    let everywhere = || tenants.iter().copied().collect::<Vec<_>>();
    let (properties, permitted): (&[&str], Vec<Uuid>) = match owner {
        // For a tenant's children the owner is the parent: keep the whole reach.
        _ if is_keyed_by_tenant(&resource.resource_type) => {
            (&[RESOURCE_ID, OWNER_TENANT_ID], everywhere())
        }
        Some(owner) if !is_consuming_subtree(request) => (&[OWNER_TENANT_ID], vec![owner]),
        _ => (&[OWNER_TENANT_ID], everywhere()),
    };
    // Alternatives: a table is filtered by the one whose column it has.
    let constraints: Vec<Constraint> = properties
        .iter()
        .filter(|property| {
            let supported = &request.context.supported_properties;
            supported.iter().any(|name| name == *property)
        })
        .map(|property| Constraint {
            predicates: vec![Predicate::In(InPredicate::new(
                *property,
                permitted.clone(),
            ))],
        })
        .collect();
    if constraints.is_empty() && request.context.require_constraints {
        return deny(DenyReason::INVALID_REQUEST);
    }
    permit(constraints)
}

fn permit(constraints: Vec<Constraint>) -> EvaluationResponse {
    EvaluationResponse {
        decision: true,
        context: EvaluationResponseContext {
            constraints,
            ..EvaluationResponseContext::default()
        },
    }
}

fn deny(code: &str) -> EvaluationResponse {
    EvaluationResponse::deny(DenyReason::new(code))
}

fn uuid_property(
    properties: &std::collections::HashMap<String, serde_json::Value>,
    key: &str,
) -> Option<Uuid> {
    properties
        .get(key)
        .and_then(serde_json::Value::as_str)
        .and_then(|text| Uuid::parse_str(text).ok())
}

#[cfg(test)]
#[path = "decision_tests.rs"]
mod decision_tests;
