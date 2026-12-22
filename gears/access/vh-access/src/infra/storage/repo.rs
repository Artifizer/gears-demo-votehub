//! [`AssignmentStore`] on the secure ORM.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{ActiveValue::Set, ColumnTrait, Condition, EntityTrait, Order};
use toolkit_db::secure::{ScopeError, SecureDeleteExt, SecureEntityExt, SecureInsertExt};
use toolkit_db::{DBProvider, DbError};
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_access_sdk::models::{NewRoleAssignment, PrincipalKind, Role, RoleAssignment};

use super::entity::{ActiveModel, Column, Entity, Model};
use crate::domain::ports::{AssignmentStore, PortError};

/// Role assignments in the gear's database.
pub struct SqlAssignmentStore {
    db: Arc<DBProvider<DbError>>,
}

impl SqlAssignmentStore {
    /// A store on `db`.
    #[must_use]
    pub fn new(db: Arc<DBProvider<DbError>>) -> Self {
        Self { db }
    }

    async fn find_equal(
        &self,
        scope: &AccessScope,
        wanted: NewRoleAssignment,
    ) -> Result<Option<RoleAssignment>, PortError> {
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let limit = match wanted.collection_id {
            Some(collection) => Column::CollectionId.eq(collection),
            None => Column::CollectionId.is_null(),
        };
        Entity::find()
            .secure()
            .scope_with(scope)
            .filter(
                Condition::all()
                    .add(Column::PrincipalId.eq(wanted.principal_id))
                    .add(Column::PrincipalKind.eq(wanted.principal_kind.as_str()))
                    .add(Column::OwnerTenantId.eq(wanted.tenant_id))
                    .add(Column::Role.eq(wanted.role.as_str()))
                    .add(limit),
            )
            .one(&conn)
            .await
            .map_err(|e| failed(&e))?
            .as_ref()
            .map(to_model)
            .transpose()
    }
}

#[async_trait]
impl AssignmentStore for SqlAssignmentStore {
    async fn held_by(
        &self,
        user_id: Uuid,
        group_ids: &[Uuid],
    ) -> Result<Vec<RoleAssignment>, PortError> {
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let mut holder = Condition::any().add(
            Condition::all()
                .add(Column::PrincipalKind.eq(PrincipalKind::User.as_str()))
                .add(Column::PrincipalId.eq(user_id)),
        );
        if !group_ids.is_empty() {
            holder = holder.add(
                Condition::all()
                    .add(Column::PrincipalKind.eq(PrincipalKind::Group.as_str()))
                    .add(Column::PrincipalId.is_in(group_ids.to_vec())),
            );
        }
        // Input of the decision itself, so no decision can scope it; the filter names
        // the caller and the caller's groups.
        Entity::find()
            .secure()
            .scope_with(&AccessScope::allow_all())
            .filter(holder)
            .all(&conn)
            .await
            .map_err(|e| failed(&e))?
            .iter()
            .map(to_model)
            .collect()
    }

    async fn list(
        &self,
        scope: &AccessScope,
        tenant_id: Option<Uuid>,
    ) -> Result<Vec<RoleAssignment>, PortError> {
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let mut query = Entity::find().secure().scope_with(scope);
        if let Some(tenant) = tenant_id {
            query = query.filter(Condition::all().add(Column::OwnerTenantId.eq(tenant)));
        }
        query
            .order_by(Column::AssignedAt, Order::Asc)
            .order_by(Column::Id, Order::Asc)
            .all(&conn)
            .await
            .map_err(|e| failed(&e))?
            .iter()
            .map(to_model)
            .collect()
    }

    async fn insert(
        &self,
        scope: &AccessScope,
        assignment: NewRoleAssignment,
        assigned_by: Uuid,
    ) -> Result<RoleAssignment, PortError> {
        if let Some(existing) = self.find_equal(scope, assignment).await? {
            return Ok(existing);
        }
        let row = Model {
            id: Uuid::new_v4(),
            owner_tenant_id: assignment.tenant_id,
            role: assignment.role.as_str().to_owned(),
            principal_kind: assignment.principal_kind.as_str().to_owned(),
            principal_id: assignment.principal_id,
            collection_id: assignment.collection_id,
            assigned_by,
            assigned_at: Utc::now(),
        };
        let active = ActiveModel {
            id: Set(row.id),
            owner_tenant_id: Set(row.owner_tenant_id),
            role: Set(row.role.clone()),
            principal_kind: Set(row.principal_kind.clone()),
            principal_id: Set(row.principal_id),
            collection_id: Set(row.collection_id),
            assigned_by: Set(row.assigned_by),
            assigned_at: Set(row.assigned_at),
        };
        let inserted = {
            let conn = self.db.conn().map_err(|e| failed(&e))?;
            Entity::insert(active.clone())
                .secure()
                .scope_with_model(scope, &active)
                .map_err(|e| failed(&e))?
                .exec(&conn)
                .await
        };
        match inserted {
            Ok(_) => to_model(&row),
            // A concurrent request assigned the same role: answer with its row.
            Err(ScopeError::Db(err)) if toolkit_db::secure::is_unique_violation(&err) => self
                .find_equal(scope, assignment)
                .await?
                .ok_or_else(|| PortError("role assignment vanished".to_owned())),
            Err(err) => Err(failed(&err)),
        }
    }

    async fn delete(&self, scope: &AccessScope, id: Uuid) -> Result<bool, PortError> {
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let deleted = Entity::delete_many()
            .secure()
            .scope_with(scope)
            .filter(Condition::all().add(Column::Id.eq(id)))
            .exec(&conn)
            .await
            .map_err(|e| failed(&e))?;
        Ok(deleted.rows_affected > 0)
    }
}

fn failed(err: &dyn std::fmt::Display) -> PortError {
    PortError(format!("role assignment store: {err}"))
}

fn to_model(row: &Model) -> Result<RoleAssignment, PortError> {
    let role = Role::parse(&row.role)
        .ok_or_else(|| PortError(format!("unknown role in assignment {}", row.id)))?;
    let principal_kind = match row.principal_kind.as_str() {
        "user" => PrincipalKind::User,
        "group" => PrincipalKind::Group,
        _ => {
            return Err(PortError(format!(
                "unknown principal kind in assignment {}",
                row.id
            )));
        }
    };
    Ok(RoleAssignment {
        id: row.id,
        tenant_id: row.owner_tenant_id,
        role,
        principal_kind,
        principal_id: row.principal_id,
        collection_id: row.collection_id,
        assigned_by: row.assigned_by,
        assigned_at: row.assigned_at,
    })
}

#[cfg(test)]
#[path = "repo_tests.rs"]
mod repo_tests;
