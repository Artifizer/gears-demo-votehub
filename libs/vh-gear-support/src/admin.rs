//! The `AdminResourcesV1` provider of a gear (docs/arch/product-administration.md §3.1).
//!
//! A gear writes an [`AdminView`] for each of its admin resource types: how its records
//! look to a product administrator, and how an edit reaches the gear's own rules. The
//! [`Provider`] does what is the same for every gear: it asks the PDP with the admin
//! resource type, refuses fields that are unknown or read-only and edits of an old version,
//! and recognizes an edit it is sent twice. The gear registers it in `init` under its
//! provider plugin instance (published with the gear's GTS documents), where Product Admin
//! resolves it.

use std::sync::Arc;

use async_trait::async_trait;
use authz_resolver_sdk::{PolicyEnforcer, ResourceType};
use chrono::NaiveDate;
use serde_json::{Map, Value};
use toolkit::GearCtx;
use toolkit::client_hub::ClientScope;
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::{AccessScope, SecurityContext};
use uuid::Uuid;
use vh_product_admin_sdk::gts::{OVERVIEW_TYPE, actions, provider_instance};
use vh_product_admin_sdk::models::{
    AdminField, AdminFigures, AdminItem, AdminPage, AdminQuery, AdminResourceType, AdminUpdate,
    AdminUpdateOutcome, FieldChange,
};
use vh_product_admin_sdk::{AdminResourceError, AdminResourcesV1};

use crate::pep::{ACCESS_DENIED, RESOURCE_PROPERTIES};

/// PEP descriptor of the platform-wide figures.
const OVERVIEW: ResourceType = ResourceType::from_static(OVERVIEW_TYPE, RESOURCE_PROPERTIES);

/// An admin resource type of a gear.
#[derive(Debug, Clone, Copy)]
pub struct AdminType {
    /// GTS type id (`gts.vh.votehub.admin.*`).
    pub type_id: &'static str,
    /// Display name.
    pub display_name: &'static str,
    /// Fields of the projection, list columns in order.
    pub fields: &'static [&'static str],
    /// Fields only the detail view shows.
    pub details: &'static [&'static str],
    /// Fields `product_admin` may edit (none: read-only type).
    pub editable: &'static [&'static str],
    /// Fields `q` searches.
    pub searchable: &'static [&'static str],
    /// Fields `$filter` takes.
    pub filterable: &'static [&'static str],
}

impl AdminType {
    fn describe(&self, gear: &str) -> AdminResourceType {
        let mut supported = vec![actions::LIST.to_owned(), actions::GET.to_owned()];
        if !self.editable.is_empty() {
            supported.push(actions::UPDATE.to_owned());
        }
        AdminResourceType {
            type_id: self.type_id.to_owned(),
            display_name: self.display_name.to_owned(),
            gear: gear.to_owned(),
            fields: self
                .fields
                .iter()
                .chain(self.details)
                .map(|name| AdminField {
                    name: (*name).to_owned(),
                    read_only: !self.editable.contains(name),
                    searchable: self.searchable.contains(name),
                    filterable: self.filterable.contains(name),
                    list_column: self.fields.contains(name),
                })
                .collect(),
            actions: supported,
        }
    }

    /// One record as the contract carries it; `data` holds the fields of the type, and
    /// those without a value are left out.
    #[must_use]
    pub fn item(&self, id: Uuid, owner_tenant_id: Uuid, revision: i64, data: Value) -> AdminItem {
        let mut data = data;
        if let Value::Object(fields) = &mut data {
            fields.retain(|_, value| !value.is_null());
        }
        AdminItem {
            id,
            type_id: self.type_id.to_owned(),
            owner_tenant_id,
            version: u64::try_from(revision).unwrap_or_default(),
            data,
        }
    }
}

/// A record and the edit that changed it last.
#[derive(Debug, Clone)]
pub struct Seen {
    /// The record.
    pub item: AdminItem,
    /// Key of the last edit by a product administrator.
    pub last_edit: Option<Uuid>,
}

/// An edit whose fields are known, editable and made against the current version.
pub struct Edit<'a> {
    /// Who edits: a product administrator, or Product Admin sending an edit again.
    pub ctx: &'a SecurityContext,
    /// What the PDP permits.
    pub scope: &'a AccessScope,
    /// The record.
    pub id: Uuid,
    /// The new values.
    pub fields: &'a Map<String, Value>,
    /// The revision the edit was made against.
    pub revision: i64,
    /// Stored with the record as [`Seen::last_edit`].
    pub key: Uuid,
}

/// The records of one admin resource type.
#[async_trait]
pub trait AdminView: Send + Sync {
    /// One page of the records in `scope`.
    async fn list(
        &self,
        scope: &AccessScope,
        query: &AdminQuery,
    ) -> Result<AdminPage, CanonicalError>;

    /// One record.
    async fn get(&self, scope: &AccessScope, id: Uuid) -> Result<Option<Seen>, CanonicalError>;

    /// Applies an edit through the rules of the gear; `Aborted` when the record changed
    /// since `edit.revision`. Never called for a type without editable fields.
    async fn update(&self, edit: Edit<'_>) -> Result<AdminItem, CanonicalError> {
        Err(not_found("no editable record", edit.id))
    }
}

/// What a gear adds to the platform-wide figures.
#[async_trait]
pub trait FigureSource: Send + Sync {
    /// The figures of the records in `scope`; days are counted from `since`.
    async fn figures(
        &self,
        scope: &AccessScope,
        since: NaiveDate,
    ) -> Result<AdminFigures, CanonicalError>;
}

/// The provider of one gear.
pub struct Provider {
    gear: &'static str,
    enforcer: PolicyEnforcer,
    views: Vec<(&'static AdminType, Arc<dyn AdminView>)>,
    figures: Option<Arc<dyn FigureSource>>,
}

impl Provider {
    /// A provider for `gear`, asking `enforcer`.
    #[must_use]
    pub fn new(gear: &'static str, enforcer: PolicyEnforcer) -> Self {
        Self {
            gear,
            enforcer,
            views: Vec::new(),
            figures: None,
        }
    }

    /// Serves the records of `of` from `view`.
    #[must_use]
    pub fn view(mut self, of: &'static AdminType, view: Arc<dyn AdminView>) -> Self {
        self.views.push((of, view));
        self
    }

    /// Adds figures of the gear to the platform overview.
    #[must_use]
    pub fn figures_from(mut self, source: Arc<dyn FigureSource>) -> Self {
        self.figures = Some(source);
        self
    }

    /// Registers it in the `ClientHub`, scoped by the provider plugin instance of the
    /// gear's GTS namespace.
    pub fn register(self, ctx: &GearCtx, namespace: &str) {
        ctx.client_hub().register_scoped::<dyn AdminResourcesV1>(
            ClientScope::gts_id(&provider_instance(namespace)),
            Arc::new(self),
        );
    }

    /// The type and its view, if the gear has it and the caller may do `action`.
    async fn permitted(
        &self,
        ctx: &SecurityContext,
        type_id: &str,
        action: &str,
        id: Option<Uuid>,
    ) -> Result<(&'static AdminType, &dyn AdminView, AccessScope), CanonicalError> {
        let (of, view) = self
            .views
            .iter()
            .find(|(of, _)| of.type_id == type_id)
            .ok_or_else(|| {
                AdminResourceError::not_found(format!(
                    "{type_id} is not an admin type of this gear"
                ))
                .with_resource(type_id.to_owned())
                .create()
            })?;
        let resource = ResourceType::from_static(of.type_id, RESOURCE_PROPERTIES);
        let scope = crate::authorize(&self.enforcer, ctx, &resource, action, id, denied).await?;
        Ok((of, view.as_ref(), scope))
    }
}

#[async_trait]
impl AdminResourcesV1 for Provider {
    /// Type metadata only, no tenant data: no PEP call here; Product Admin asks for the
    /// registry `describe` before it calls providers.
    async fn describe(
        &self,
        _ctx: &SecurityContext,
    ) -> Result<Vec<AdminResourceType>, CanonicalError> {
        Ok(self
            .views
            .iter()
            .map(|(of, _)| of.describe(self.gear))
            .collect())
    }

    async fn list(
        &self,
        ctx: &SecurityContext,
        type_id: &str,
        query: AdminQuery,
    ) -> Result<AdminPage, CanonicalError> {
        let (_, view, scope) = self.permitted(ctx, type_id, actions::LIST, None).await?;
        view.list(&scope, &query).await
    }

    async fn get(
        &self,
        ctx: &SecurityContext,
        type_id: &str,
        id: Uuid,
    ) -> Result<AdminItem, CanonicalError> {
        let (_, view, scope) = self.permitted(ctx, type_id, actions::GET, Some(id)).await?;
        let seen = view.get(&scope, id).await?;
        seen.map(|seen| seen.item)
            .ok_or_else(|| not_found("no such record", id))
    }

    async fn update(
        &self,
        ctx: &SecurityContext,
        type_id: &str,
        id: Uuid,
        update: AdminUpdate,
    ) -> Result<AdminUpdateOutcome, CanonicalError> {
        let (of, view, scope) = self
            .permitted(ctx, type_id, actions::UPDATE, Some(id))
            .await?;
        let fields = editable(&of.describe(self.gear), &update.patch)?;
        let before = view
            .get(&scope, id)
            .await?
            .ok_or_else(|| not_found("no such record", id))?;
        let key = update.idempotency_key;
        if before.last_edit == Some(key) {
            return Ok(repeated(before.item));
        }
        if before.item.version != update.version {
            return Err(stale());
        }
        let edit = Edit {
            ctx,
            scope: &scope,
            id,
            fields,
            revision: i64::try_from(update.version).map_err(|_| stale())?,
            key,
        };
        match view.update(edit).await {
            Ok(item) => {
                let changes = changes(&before.item.data, &item.data, fields);
                Ok(AdminUpdateOutcome { item, changes })
            }
            Err(err @ CanonicalError::Aborted { .. }) => {
                // The same edit may have been sent again and won.
                match view.get(&scope, id).await? {
                    Some(now) if now.last_edit == Some(key) => Ok(repeated(now.item)),
                    _ => Err(err),
                }
            }
            Err(err) => Err(err),
        }
    }

    async fn figures(
        &self,
        ctx: &SecurityContext,
        since: NaiveDate,
    ) -> Result<AdminFigures, CanonicalError> {
        let scope =
            crate::authorize(&self.enforcer, ctx, &OVERVIEW, actions::GET, None, denied).await?;
        match &self.figures {
            Some(source) => source.figures(&scope, since).await,
            None => Ok(AdminFigures::default()),
        }
    }
}

/// The fields of a patch, if `of` has them all and lets a product administrator edit them.
///
/// # Errors
/// `InvalidArgument` for an empty patch and for an unknown or read-only field.
pub fn editable<'a>(
    of: &AdminResourceType,
    patch: &'a Value,
) -> Result<&'a Map<String, Value>, CanonicalError> {
    let refuse = |field: &str, why: String, reason: &str| {
        AdminResourceError::invalid_argument()
            .with_field_violation(field, why, reason)
            .create()
    };
    let fields = patch
        .as_object()
        .filter(|fields| !fields.is_empty())
        .ok_or_else(|| {
            refuse(
                "patch",
                "an object with the fields to change is required".to_owned(),
                "EMPTY_PATCH",
            )
        })?;
    for name in fields.keys() {
        match of.fields.iter().find(|field| field.name == *name) {
            Some(field) if !field.read_only => {}
            Some(_) => {
                let why = format!("{name} cannot be changed here");
                return Err(refuse(name, why, "READ_ONLY"));
            }
            None => {
                return Err(refuse(
                    name,
                    format!("{name} is not a field"),
                    "UNKNOWN_FIELD",
                ));
            }
        }
    }
    Ok(fields)
}

/// What an edit of `fields` changed.
#[must_use]
pub fn changes(before: &Value, after: &Value, fields: &Map<String, Value>) -> Vec<FieldChange> {
    let of = |data: &Value, field: &str| data.get(field).cloned().unwrap_or(Value::Null);
    fields
        .keys()
        .map(|field| FieldChange {
            field: field.clone(),
            before: of(before, field),
            after: of(after, field),
        })
        .filter(|change| change.before != change.after)
        .collect()
}

/// The answer to an edit that was applied before. Its sender knows what it changed.
fn repeated(item: AdminItem) -> AdminUpdateOutcome {
    AdminUpdateOutcome {
        item,
        changes: Vec::new(),
    }
}

/// The value of an edited field.
///
/// # Errors
/// `InvalidArgument` when it has the wrong type.
pub fn value<T: serde::de::DeserializeOwned>(
    fields: &Map<String, Value>,
    field: &str,
) -> Result<Option<T>, CanonicalError> {
    let Some(value) = fields.get(field) else {
        return Ok(None);
    };
    serde_json::from_value(value.clone())
        .map(Some)
        .map_err(|err| {
            AdminResourceError::invalid_argument()
                .with_field_violation(field, err.to_string(), "INVALID_VALUE")
                .create()
        })
}

fn denied() -> CanonicalError {
    AdminResourceError::permission_denied()
        .with_reason(ACCESS_DENIED)
        .create()
}

fn not_found(why: &str, id: Uuid) -> CanonicalError {
    AdminResourceError::not_found(why)
        .with_resource(id.to_string())
        .create()
}

fn stale() -> CanonicalError {
    AdminResourceError::aborted("the record changed since it was loaded; load it again")
        .with_reason("STALE_VERSION")
        .create()
}

#[cfg(test)]
#[cfg(feature = "test-util")]
#[path = "admin_tests.rs"]
mod admin_tests;
