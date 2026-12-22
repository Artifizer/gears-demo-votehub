//! The decision: the caller's assignments, narrowed by the role matrix, turned into the
//! tenants the caller may act in (docs/arch/authorization.md §3).
//!
//! * An assignment applies at its tenant and below it, down to self-managed tenants
//!   (VH-ROLE-002, VH-AZ-002). Product roles and the platform operator cross barriers,
//!   and only the root tenant can hold them (VH-ROLE-004). Whether barriers apply is the
//!   role's property: the request's `barrier_mode` cannot widen it.
//! * An assignment outside the caller's own account is ignored: a user belongs to one
//!   organization (VH-ORG-008).
//! * A manager limited to election collections reaches election data of those collections
//!   only (VH-ROLE-003). A PEP that cannot tell collections apart gets no constraint for
//!   such a role, so the role gives nothing there.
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
    Audience, Grantee, TENANT, USER, audience_of, is_collected, is_event_type, permits,
    permits_any_user,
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

/// The property that names the election collection of a row.
const COLLECTION_ID: &str = "collection_id";

/// A role held at a tenant.
#[domain_model]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Held {
    /// What is held.
    pub grantee: Grantee,
    /// Where.
    pub tenant_id: Uuid,
    /// The election collection it is limited to.
    pub collection_id: Option<Uuid>,
}

/// Where the caller may act: whole tenants, and single collections of tenants.
#[domain_model]
#[derive(Debug, Default)]
struct Reach {
    tenants: BTreeSet<Uuid>,
    /// Tenants by collection.
    collections: BTreeMap<Uuid, BTreeSet<Uuid>>,
}

impl Reach {
    fn retain(&mut self, keep: impl Fn(&Uuid) -> bool) {
        self.tenants.retain(&keep);
        for tenants in self.collections.values_mut() {
            tenants.retain(&keep);
        }
        self.collections.retain(|_, tenants| !tenants.is_empty());
    }

    fn is_empty(&self) -> bool {
        self.tenants.is_empty() && self.collections.is_empty()
    }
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
                collection_id: assignment.collection_id,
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

    /// The election collections a manager is limited to, per tenant. A tenant where the
    /// role also applies without a limit is not listed.
    ///
    /// # Errors
    /// A dependency failed.
    pub async fn collections_by_tenant(
        &self,
        user_id: Uuid,
        home: Uuid,
    ) -> Result<BTreeMap<Uuid, BTreeSet<Uuid>>, PortError> {
        let mut limited: BTreeMap<Uuid, BTreeSet<Uuid>> = BTreeMap::new();
        let mut unlimited = BTreeSet::new();
        for held in self.held(user_id, home).await? {
            if held.grantee != Grantee::Role(Role::ElectionManager) {
                continue;
            }
            let tenants = self.reach(held).await?;
            match held.collection_id {
                None => unlimited.extend(tenants),
                Some(collection) => {
                    for tenant in tenants {
                        limited.entry(tenant).or_default().insert(collection);
                    }
                }
            }
        }
        limited.retain(|tenant, _| !unlimited.contains(tenant));
        Ok(limited)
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

        let mut reach = Reach::default();
        if subject.subject_type.as_deref() == Some(AM_SYSTEM.0) && subject.id == AM_SYSTEM.1 {
            if permits(Grantee::PlatformOperator, resource_type, action) {
                let root = self.directory.root().await?;
                reach
                    .tenants
                    .extend(self.directory.subtree(root, true).await?);
            }
        } else {
            let home = uuid_property(&subject.properties, "tenant_id").filter(|id| !id.is_nil());
            let Some(home) = home else {
                return Ok(deny(DenyReason::INVALID_REQUEST));
            };
            if permits_any_user(resource_type, action) {
                reach.tenants.insert(home);
            }
            let all_held = self.held(subject.id, home).await?;
            for held in &all_held {
                if !permits(held.grantee, resource_type, action) {
                    continue;
                }
                let tenants = self.reach(*held).await?;
                match held.collection_id.filter(|_| is_collected(resource_type)) {
                    None => reach.tenants.extend(tenants),
                    Some(id) => reach.collections.entry(id).or_default().extend(tenants),
                }
            }
            let audience = audience_of(resource_type);
            if action == "consume" && reach.is_empty() && !audience.is_empty() {
                return self.subscription(request, home, &all_held, audience).await;
            }
        }
        // The Event Broker asks for an event type in the caller's own tenant and names the
        // event's tenant as the owner. The owner must be within reach, not in the context.
        let is_publishing = action == "produce" && is_event_type(resource_type);
        if !(is_publishing && request.resource.properties.contains_key(OWNER_TENANT_ID)) {
            self.narrow_to_context(request, &mut reach).await?;
        }
        Ok(respond(request, &reach))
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
            let mut reach = Reach::default();
            let (event_type, addressed_to) = match *of_type {
                Audience::Role(event_type) => {
                    for held in held {
                        // An event does not say its collection, so a limited manager
                        // hears none and reads the figures instead.
                        if held.collection_id.is_none()
                            && permits(held.grantee, event_type, "consume")
                        {
                            reach.tenants.extend(self.reach(*held).await?);
                        }
                    }
                    (event_type, None)
                }
                Audience::Recipient(event_type) => {
                    let account = self.directory.account_of(home).await?;
                    reach
                        .tenants
                        .extend(self.directory.subtree(account, false).await?);
                    (event_type, Some(request.subject.id))
                }
            };
            self.narrow_to_context(request, &mut reach).await?;
            if reach.is_empty() {
                continue;
            }
            let mut predicates = vec![
                Predicate::In(InPredicate::new(OWNER_TENANT_ID, reach.tenants)),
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
        reach: &mut Reach,
    ) -> Result<(), PortError> {
        let Some(context) = &request.context.tenant_context else {
            return Ok(());
        };
        let Some(root) = context.root_id else {
            return Ok(());
        };
        if context.mode == TenantMode::RootOnly {
            reach.retain(|id| *id == root);
        } else {
            let inside = self.directory.subtree(root, true).await?;
            reach.retain(|id| inside.contains(id));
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

fn respond(request: &EvaluationRequest, reach: &Reach) -> EvaluationResponse {
    let resource = &request.resource;
    let within = |tenants: &BTreeSet<Uuid>| -> Vec<Uuid> { tenants.iter().copied().collect() };
    let mut whole = within(&reach.tenants);
    let mut limited: Vec<(Uuid, Vec<Uuid>)> = reach
        .collections
        .iter()
        .map(|(collection, tenants)| (*collection, within(tenants)))
        .collect();
    let mut properties: &[&str] = &[OWNER_TENANT_ID];
    if resource.properties.contains_key(OWNER_TENANT_ID) {
        // Malformed, or not permitted there: it must not widen to every tenant.
        let Some(owner) = uuid_property(&resource.properties, OWNER_TENANT_ID) else {
            return deny(DenyReason::INSUFFICIENT_PERMISSIONS);
        };
        let is_whole = whole.contains(&owner);
        limited.retain(|(_, tenants)| tenants.contains(&owner));
        if !is_whole && limited.is_empty() {
            return deny(DenyReason::INSUFFICIENT_PERMISSIONS);
        }
        // For a tenant's children the owner is the parent: keep the whole reach.
        if !is_keyed_by_tenant(&resource.resource_type) && !is_consuming_subtree(request) {
            whole = if is_whole { vec![owner] } else { Vec::new() };
            for (_, tenants) in &mut limited {
                *tenants = vec![owner];
            }
        }
    }
    if is_keyed_by_tenant(&resource.resource_type) {
        properties = &[RESOURCE_ID, OWNER_TENANT_ID];
    }
    if whole.is_empty() && limited.is_empty() {
        return deny(DenyReason::INSUFFICIENT_PERMISSIONS);
    }
    let supported = &request.context.supported_properties;
    let is_supported = |property: &str| supported.iter().any(|name| name == property);
    // Alternatives: a table is filtered by the one whose column it has.
    let mut constraints: Vec<Constraint> = properties
        .iter()
        .filter(|property| is_supported(property) && !whole.is_empty())
        .map(|property| Constraint {
            predicates: vec![Predicate::In(InPredicate::new(*property, whole.clone()))],
        })
        .collect();
    if is_supported(OWNER_TENANT_ID) && is_supported(COLLECTION_ID) {
        constraints.extend(limited.into_iter().map(|(collection, tenants)| Constraint {
            predicates: vec![
                Predicate::In(InPredicate::new(OWNER_TENANT_ID, tenants)),
                Predicate::Eq(EqPredicate::new(COLLECTION_ID, collection)),
            ],
        }));
    }
    if constraints.is_empty() {
        if whole.is_empty() {
            return deny(DenyReason::INSUFFICIENT_PERMISSIONS);
        }
        if request.context.require_constraints {
            return deny(DenyReason::INVALID_REQUEST);
        }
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
