//! Changes by product administrators, none without an audit record
//! (docs/arch/product-administration.md §3.4).
//!
//! A change is written to the audit as `pending`, sent to the gear that owns the resource
//! under the id of the record, and settled with the gear's answer. When the answer does not
//! arrive, the change is sent again: the gear recognizes the id of the last change it
//! applied. It remembers only that one, so an unsettled change of a resource is settled
//! before the next one is made.

use std::sync::Arc;

use chrono::{DateTime, SubsecRound, Utc};
use serde_json::{Map, Value};
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::{AccessScope, SecurityContext};
use uuid::Uuid;
use vh_gear_support::admin::{changes, editable};
use vh_product_admin_sdk::gts::actions;
use vh_product_admin_sdk::models::{
    AdminItem, AdminResourceType, AdminUpdate, AdminUpdateOutcome, AuditOutcome, AuditRecord,
};
use vh_product_admin_sdk::{AdminResourceError, AdminResourcesV1};

use super::ports::{AuditStore, Entry, Settled};

/// A resource and the gear that owns it.
#[domain_model]
pub struct Target<'a> {
    /// The gear.
    pub provider: &'a dyn AdminResourcesV1,
    /// Its type.
    pub of: &'a AdminResourceType,
    /// The resource.
    pub id: Uuid,
}

/// See the module.
#[domain_model]
pub struct Changes {
    audit: Arc<dyn AuditStore>,
    /// Sends changes of others again.
    identity: SecurityContext,
}

impl Changes {
    /// Changes audited in `audit`; those of others are sent again as `identity`.
    #[must_use]
    pub fn new(audit: Arc<dyn AuditStore>, identity: SecurityContext) -> Self {
        Self { audit, identity }
    }

    /// Makes a change for a product administrator whom the PDP permits `scope`.
    ///
    /// # Errors
    /// The refusal of the gear; `InvalidArgument` for a field that cannot be edited and
    /// for an idempotency key of another change.
    pub async fn make(
        &self,
        ctx: &SecurityContext,
        scope: &AccessScope,
        target: Target<'_>,
        update: AdminUpdate,
        at: DateTime<Utc>,
    ) -> Result<AdminUpdateOutcome, CanonicalError> {
        let fields = editable(target.of, &update.patch)?;
        if let Some(known) = self.audit.find(scope, update.idempotency_key).await? {
            return self.repeat(ctx, scope, &target, &update, known).await;
        }
        let type_id = target.of.type_id.as_str();
        for unsettled in self.audit.pending_of(scope, type_id, target.id).await? {
            let sent = self
                .send(&self.identity, scope, target.provider, &unsettled)
                .await;
            if let Err(err) = sent
                && !is_refusal(&err)
            {
                return Err(err);
            }
        }
        let current = target.provider.get(ctx, type_id, target.id).await?;
        let entry = entry(ctx, &current, fields, &update, at);
        if self.audit.insert(scope, &entry).await? {
            return self.send(ctx, scope, target.provider, &entry).await;
        }
        // The same request arrived twice at once.
        let known = self.audit.find(scope, update.idempotency_key).await?;
        match known {
            Some(known) => self.repeat(ctx, scope, &target, &update, known).await,
            None => Err(key_taken()),
        }
    }

    /// Answers a change that was sent before.
    async fn repeat(
        &self,
        ctx: &SecurityContext,
        scope: &AccessScope,
        target: &Target<'_>,
        update: &AdminUpdate,
        known: Entry,
    ) -> Result<AdminUpdateOutcome, CanonicalError> {
        let record = &known.record;
        let is_same = record.actor_id == ctx.subject_id()
            && record.target_type == target.of.type_id
            && record.target_id == target.id
            && known.version == update.version
            && known.patch == update.patch;
        if !is_same {
            return Err(key_taken());
        }
        match record.outcome {
            AuditOutcome::Pending => self.send(ctx, scope, target.provider, &known).await,
            AuditOutcome::Applied => Ok(AdminUpdateOutcome {
                item: target
                    .provider
                    .get(ctx, &record.target_type, record.target_id)
                    .await?,
                changes: known.record.changes,
            }),
            AuditOutcome::Rejected => Err(AdminResourceError::failed_precondition()
                .with_precondition_violation(
                    "idempotency_key",
                    known
                        .record
                        .error
                        .unwrap_or_else(|| "the change was refused".to_owned()),
                    "REFUSED_BEFORE",
                )
                .create()),
        }
    }

    /// Sends a pending change to the gear and records its answer.
    ///
    /// # Errors
    /// The refusal of the gear, which is recorded, or a failure, which leaves the change
    /// pending.
    pub async fn send(
        &self,
        ctx: &SecurityContext,
        scope: &AccessScope,
        provider: &dyn AdminResourcesV1,
        entry: &Entry,
    ) -> Result<AdminUpdateOutcome, CanonicalError> {
        let record = &entry.record;
        let update = AdminUpdate {
            patch: entry.patch.clone(),
            reason: record.reason.clone(),
            version: entry.version,
            idempotency_key: record.id,
        };
        let sent = provider
            .update(ctx, &record.target_type, record.target_id, update)
            .await;
        let settled = match sent {
            Ok(mut done) => {
                // A gear that has seen the change before does not know what it changed.
                if done.changes.is_empty() {
                    done.changes.clone_from(&record.changes);
                }
                let settled = Settled {
                    outcome: AuditOutcome::Applied,
                    changes: done.changes.clone(),
                    error: None,
                };
                (settled, Ok(done))
            }
            Err(err) if is_refusal(&err) => {
                let settled = Settled {
                    outcome: AuditOutcome::Rejected,
                    changes: record.changes.clone(),
                    error: Some(err.to_string()),
                };
                (settled, Err(err))
            }
            Err(err) => return Err(err),
        };
        let (settled, answer) = settled;
        if let Err(err) = self.audit.settle(scope, record.id, &settled).await {
            // The change stays pending, and the reconciler settles it.
            tracing::warn!(audit_id = %record.id, error = %err, "the outcome of a change is not recorded yet");
        }
        answer
    }

    /// The changes from before `at` that have no outcome.
    ///
    /// # Errors
    /// The database fails.
    pub async fn unsettled(
        &self,
        scope: &AccessScope,
        at: DateTime<Utc>,
    ) -> Result<Vec<Entry>, CanonicalError> {
        self.audit.pending_before(scope, at).await
    }
}

/// The pending record of a change to `current`.
fn entry(
    ctx: &SecurityContext,
    current: &AdminItem,
    fields: &Map<String, Value>,
    update: &AdminUpdate,
    at: DateTime<Utc>,
) -> Entry {
    let mut expected = current.data.clone();
    merge(&mut expected, &update.patch);
    let label = ["title", "name"]
        .iter()
        .find_map(|name| current.data.get(name))
        .and_then(Value::as_str);
    Entry {
        record: AuditRecord {
            id: update.idempotency_key,
            // As databases keep it.
            at: at.trunc_subsecs(6),
            actor_id: ctx.subject_id(),
            action: actions::UPDATE.to_owned(),
            target_type: current.type_id.clone(),
            target_id: current.id,
            target_label: label.map(str::to_owned),
            owner_tenant_id: current.owner_tenant_id,
            changes: changes(&current.data, &expected, fields),
            reason: update.reason.trim().to_owned(),
            outcome: AuditOutcome::Pending,
            error: None,
        },
        patch: update.patch.clone(),
        version: update.version,
    }
}

/// Applies a JSON merge patch (RFC 7396).
fn merge(target: &mut Value, patch: &Value) {
    let Value::Object(patch) = patch else {
        *target = patch.clone();
        return;
    };
    if !target.is_object() {
        *target = Value::Object(Map::new());
    }
    let Value::Object(fields) = target else {
        return;
    };
    for (name, value) in patch {
        if value.is_null() {
            fields.remove(name);
        } else {
            merge(fields.entry(name.clone()).or_insert(Value::Null), value);
        }
    }
}

/// Whether the gear has decided against the change, as opposed to not having answered.
fn is_refusal(err: &CanonicalError) -> bool {
    !matches!(
        err,
        CanonicalError::Internal { .. }
            | CanonicalError::Unknown { .. }
            | CanonicalError::ServiceUnavailable { .. }
            | CanonicalError::DeadlineExceeded { .. }
            | CanonicalError::Cancelled { .. }
            | CanonicalError::ResourceExhausted { .. }
    )
}

fn key_taken() -> CanonicalError {
    AdminResourceError::invalid_argument()
        .with_field_violation(
            "idempotency_key",
            "the key belongs to another change",
            "KEY_TAKEN",
        )
        .create()
}

#[cfg(test)]
#[path = "changes_tests.rs"]
mod changes_tests;
