//! No change without an audit record, whatever happens in between.

use std::sync::atomic::Ordering;

use serde_json::{Value, json};
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::AccessScope;
use vh_gear_support::testing::{admin_edit, user_context};
use vh_product_admin_sdk::models::{
    AdminUpdate, AdminUpdateOutcome, AuditOutcome, AuditQuery, AuditRecord, FieldChange,
};

use super::merge;
use crate::domain::ports::AuditStore;
use crate::domain::test_support::{ELECTION, ID, OWNER, World, later};

impl World {
    async fn change(&self, edit: AdminUpdate) -> Result<AdminUpdateOutcome, CanonicalError> {
        let type_id = ELECTION.type_id.to_owned();
        self.service
            .update(&user_context(), type_id, ID, edit)
            .await
    }

    /// The audit, newest first.
    async fn records(&self) -> Vec<AuditRecord> {
        let query = AuditQuery::default();
        let page = self.audit.list(&AccessScope::allow_all(), &query).await;
        page.unwrap().items
    }

    async fn outcomes(&self) -> Vec<AuditOutcome> {
        self.records().await.iter().map(|r| r.outcome).collect()
    }
}

fn title(before: &str, after: &str) -> FieldChange {
    FieldChange {
        field: "title".to_owned(),
        before: json!(before),
        after: json!(after),
    }
}

#[tokio::test]
async fn a_change_is_audited_with_who_what_and_why() {
    let world = World::new().await;
    let edit = admin_edit(1, 7, json!({"title": "Senate"}));
    let done = world.change(edit.clone()).await.unwrap();
    assert_eq!(done.changes, [title("Council", "Senate")]);
    let [record] = world.records().await.try_into().unwrap();
    assert_eq!(record.id, edit.idempotency_key);
    assert_eq!(record.actor_id, user_context().subject_id());
    assert_eq!(record.target_label.as_deref(), Some("Council"));
    assert_eq!(record.owner_tenant_id, OWNER);
    assert_eq!(record.reason, edit.reason);
    assert_eq!(record.changes, done.changes);
    assert_eq!(record.outcome, AuditOutcome::Applied);
}

#[tokio::test]
async fn a_refusal_is_audited_and_a_field_that_cannot_be_edited_is_not_kept() {
    let world = World::new().await;
    let stale = world
        .change(admin_edit(9, 1, json!({"title": "Late"})))
        .await;
    assert!(matches!(stale, Err(CanonicalError::Aborted { .. })));
    let [record] = world.records().await.try_into().unwrap();
    assert_eq!(record.outcome, AuditOutcome::Rejected);
    assert!(record.error.is_some());
    for patch in [
        json!({"status": "open"}),
        json!({"token": "s3cret"}),
        json!({}),
    ] {
        let refused = world.change(admin_edit(1, 2, patch)).await;
        assert!(matches!(
            refused,
            Err(CanonicalError::InvalidArgument { .. })
        ));
    }
    assert_eq!(world.records().await.len(), 1);
    assert_eq!(world.gear.title(), "Council");
}

#[tokio::test]
async fn a_change_sent_twice_is_made_once() {
    let world = World::new().await;
    let edit = admin_edit(1, 7, json!({"title": "Senate"}));
    let done = world.change(edit.clone()).await.unwrap();
    assert_eq!(world.change(edit).await.unwrap(), done);
    assert_eq!((world.gear.version(), world.records().await.len()), (2, 1));

    let other = world
        .change(admin_edit(2, 7, json!({"title": "Other"})))
        .await;
    assert!(matches!(other, Err(CanonicalError::InvalidArgument { .. })));

    let refused = admin_edit(1, 8, json!({"title": "Late"}));
    world.change(refused.clone()).await.unwrap_err();
    let again = world.change(refused).await;
    assert!(matches!(
        again,
        Err(CanonicalError::FailedPrecondition { .. })
    ));
    assert_eq!(world.gear.title(), "Senate");
}

#[tokio::test]
async fn a_change_whose_answer_was_lost_is_settled_later() {
    let world = World::new().await;
    world.gear.loses_answer.store(true, Ordering::SeqCst);
    let lost = world
        .change(admin_edit(1, 7, json!({"title": "Senate"})))
        .await;
    assert!(matches!(
        lost,
        Err(CanonicalError::ServiceUnavailable { .. })
    ));
    assert_eq!(world.outcomes().await, [AuditOutcome::Pending]);
    assert_eq!(world.gear.title(), "Senate");

    world.gear.is_down.store(true, Ordering::SeqCst);
    world.service.reconcile(later()).await.unwrap();
    assert_eq!(world.outcomes().await, [AuditOutcome::Pending]);

    world.gear.is_down.store(false, Ordering::SeqCst);
    world.service.reconcile(later()).await.unwrap();
    let [record] = world.records().await.try_into().unwrap();
    assert_eq!(record.outcome, AuditOutcome::Applied);
    assert_eq!(record.changes, [title("Council", "Senate")]);
    assert_eq!(record.actor_id, user_context().subject_id());
    assert_eq!(world.gear.version(), 2);
}

#[tokio::test]
async fn an_unsettled_change_is_settled_before_the_next_one() {
    let world = World::new().await;
    world.gear.loses_answer.store(true, Ordering::SeqCst);
    let lost = admin_edit(1, 7, json!({"title": "Senate"}));
    world.change(lost).await.unwrap_err();
    // The next change would replace the only id the gear remembers.
    let next = admin_edit(2, 8, json!({"title": "Assembly"}));
    world.change(next).await.unwrap();
    assert_eq!(world.outcomes().await, [AuditOutcome::Applied; 2]);
    assert_eq!(world.gear.title(), "Assembly");
}

#[test]
fn a_patch_is_merged_as_rfc_7396_says() {
    for (before, patch, after) in [
        (
            json!({"a": 1, "b": 2}),
            json!({"b": null, "c": 3}),
            json!({"a": 1, "c": 3}),
        ),
        (
            json!({"a": {"b": 1}}),
            json!({"a": {"c": {"d": 1}}}),
            json!({"a": {"b": 1, "c": {"d": 1}}}),
        ),
        (json!({"a": [1]}), json!({"a": [2]}), json!({"a": [2]})),
        (json!({"a": 1}), json!({"a": {"b": null}}), json!({"a": {}})),
    ] {
        let mut merged: Value = before;
        merge(&mut merged, &patch);
        assert_eq!(merged, after);
    }
}
