use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use serde_json::{Value, json};
use toolkit_canonical_errors::CanonicalError;
use toolkit_gts::gts_id;
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_product_admin_sdk::AdminResourcesV1;
use vh_product_admin_sdk::models::{AdminItem, AdminPage, AdminQuery, AdminUpdate};

use super::{AdminType, AdminView, Edit, Provider, Seen};
use crate::testing::{RecordingPdp, user_context};

const ELECTION: &str = gts_id!("vh.votehub.admin.election.v1~");
const TYPE: AdminType = AdminType {
    type_id: ELECTION,
    display_name: "Elections",
    fields: &["title", "status"],
    details: &["description"],
    editable: &["title"],
    searchable: &["title"],
    filterable: &["status"],
};
const ID: Uuid = Uuid::from_u128(7);

/// One election in memory.
struct One(Mutex<(String, i64, Option<Uuid>)>);

fn provider(pdp: &Arc<RecordingPdp>) -> Provider {
    let one = One(Mutex::new(("Council".to_owned(), 3, None)));
    Provider::new("elections", pdp.enforcer()).view(&TYPE, Arc::new(one))
}

impl One {
    fn item(&self) -> AdminItem {
        let (title, revision, _) = &*self.0.lock().unwrap();
        let data = json!({"title": title, "status": "open", "description": null});
        TYPE.item(ID, Uuid::from_u128(1), *revision, data)
    }
}

#[async_trait]
impl AdminView for One {
    async fn list(&self, _: &AccessScope, _: &AdminQuery) -> Result<AdminPage, CanonicalError> {
        Ok(AdminPage {
            items: vec![self.item()],
            next_cursor: None,
        })
    }

    async fn get(&self, _: &AccessScope, id: Uuid) -> Result<Option<Seen>, CanonicalError> {
        let last_edit = self.0.lock().unwrap().2;
        Ok((id == ID).then(|| Seen {
            item: self.item(),
            last_edit,
        }))
    }

    async fn update(&self, edit: Edit<'_>) -> Result<AdminItem, CanonicalError> {
        let title = super::value::<String>(edit.fields, "title")?.unwrap();
        *self.0.lock().unwrap() = (title, edit.revision + 1, Some(edit.key));
        Ok(self.item())
    }
}

fn edit(patch: Value, version: u64, key: u128) -> AdminUpdate {
    AdminUpdate {
        patch,
        reason: "a typo in the title".to_owned(),
        version,
        idempotency_key: Uuid::from_u128(key),
    }
}

#[tokio::test]
async fn a_type_says_what_can_be_done_with_its_fields() {
    let pdp = RecordingPdp::permitting();
    let types = provider(&pdp).describe(&user_context()).await.unwrap();
    assert_eq!(types.len(), 1);
    assert_eq!(types[0].actions, ["list", "get", "update"]);
    let flags: Vec<_> = types[0]
        .fields
        .iter()
        .map(|f| {
            (
                f.name.as_str(),
                f.read_only,
                f.searchable,
                f.filterable,
                f.list_column,
            )
        })
        .collect();
    assert_eq!(
        flags,
        [
            ("title", false, true, false, true),
            ("status", true, false, true, true),
            ("description", true, false, false, false),
        ]
    );
    assert!(pdp.asked().is_empty());
}

#[tokio::test]
async fn every_call_is_authorized_with_the_admin_type() {
    let pdp = RecordingPdp::permitting();
    let provider = provider(&pdp);
    let ctx = user_context();
    let page = provider.list(&ctx, ELECTION, AdminQuery::default()).await;
    assert_eq!(
        page.unwrap().items[0].data,
        json!({"title": "Council", "status": "open"})
    );
    provider.get(&ctx, ELECTION, ID).await.unwrap();
    let changed = provider
        .update(&ctx, ELECTION, ID, edit(json!({"title": "Senate"}), 3, 5))
        .await
        .unwrap();
    assert_eq!(changed.item.version, 4);
    let asked: Vec<_> = pdp.asked().into_iter().map(|(_, action)| action).collect();
    assert_eq!(asked, ["list", "get", "update"]);

    let refused = super::Provider::new("elections", RecordingPdp::denying().enforcer())
        .view(&TYPE, Arc::new(One(Mutex::default())))
        .get(&ctx, ELECTION, ID)
        .await;
    assert!(
        matches!(refused, Err(CanonicalError::PermissionDenied { .. })),
        "{refused:?}"
    );
}

#[tokio::test]
async fn an_edit_applies_once_and_says_what_it_changed() {
    let pdp = RecordingPdp::permitting();
    let provider = provider(&pdp);
    let ctx = user_context();
    let send = |patch, version, key| provider.update(&ctx, ELECTION, ID, edit(patch, version, key));

    let first = send(json!({"title": "Senate"}), 3, 5).await.unwrap();
    assert_eq!(first.changes.len(), 1);
    assert_eq!(first.changes[0].before, json!("Council"));
    assert_eq!(first.changes[0].after, json!("Senate"));

    let again = send(json!({"title": "Senate"}), 3, 5).await.unwrap();
    assert_eq!((again.item.version, again.changes.len()), (4, 0));

    let old = send(json!({"title": "Board"}), 3, 6).await;
    assert!(
        matches!(old, Err(CanonicalError::Aborted { .. })),
        "{old:?}"
    );
}

#[tokio::test]
async fn only_known_editable_fields_are_taken() {
    let pdp = RecordingPdp::permitting();
    let provider = provider(&pdp);
    for patch in [
        json!({"status": "draft"}),
        json!({"title": "x", "owner": 1}),
        json!({}),
        json!("title"),
        json!({"title": 5}),
    ] {
        let refused = provider
            .update(&user_context(), ELECTION, ID, edit(patch, 3, 5))
            .await;
        assert!(
            matches!(refused, Err(CanonicalError::InvalidArgument { .. })),
            "{refused:?}"
        );
    }
}

#[tokio::test]
async fn another_gears_type_and_an_unknown_record_are_not_found() {
    let pdp = RecordingPdp::permitting();
    let provider = provider(&pdp);
    let delivery = gts_id!("vh.votehub.admin.delivery.v1~");
    let result = provider
        .list(&user_context(), delivery, AdminQuery::default())
        .await;
    assert!(
        matches!(result, Err(CanonicalError::NotFound { .. })),
        "{result:?}"
    );
    assert!(pdp.asked().is_empty());
    let result = provider
        .get(&user_context(), ELECTION, Uuid::from_u128(8))
        .await;
    assert!(
        matches!(result, Err(CanonicalError::NotFound { .. })),
        "{result:?}"
    );
}
