//! In-memory ports for the domain tests: a university with two faculties, another
//! university, and a user group nested in another.

use std::sync::Mutex;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use toolkit_security::AccessScope;
use toolkit_security::pep_properties::OWNER_TENANT_ID;
use uuid::Uuid;
use vh_access_sdk::models::{MyGroup, NewRoleAssignment, PrincipalKind, Role, RoleAssignment};

use super::ports::{AssignmentStore, Directory, PortError, TenantNode};

pub const ROOT: Uuid = Uuid::from_u128(0x10);
pub const NORTH: Uuid = Uuid::from_u128(0x20);
pub const ENGINEERING: Uuid = Uuid::from_u128(0x21);
pub const SCIENCES: Uuid = Uuid::from_u128(0x22);
pub const SOUTH: Uuid = Uuid::from_u128(0x30);
pub const USER: Uuid = Uuid::from_u128(0x100);
/// Grandparent group of `USER`'s group, in `NORTH`.
pub const STUDENTS: Uuid = Uuid::from_u128(0x200);
pub const SOUTH_GROUP: Uuid = Uuid::from_u128(0x201);

/// Election collections of `NORTH`.
pub const COUNCIL: Uuid = Uuid::from_u128(0x300);
pub const BOARD: Uuid = Uuid::from_u128(0x301);
pub const SOUTH_COLLECTION: Uuid = Uuid::from_u128(0x302);

/// (tenant, parent, self-managed)
const TREE: [(Uuid, Option<Uuid>, bool); 5] = [
    (ROOT, None, false),
    (NORTH, Some(ROOT), true),
    (ENGINEERING, Some(NORTH), false),
    (SCIENCES, Some(NORTH), false),
    (SOUTH, Some(ROOT), true),
];

#[derive(Default)]
pub struct FakeDirectory {
    pub down: bool,
}

impl FakeDirectory {
    fn check(&self) -> Result<(), PortError> {
        if self.down {
            Err(PortError("down".to_owned()))
        } else {
            Ok(())
        }
    }
}

#[async_trait]
impl Directory for FakeDirectory {
    async fn subtree(
        &self,
        tenant_id: Uuid,
        across_barriers: bool,
    ) -> Result<Vec<Uuid>, PortError> {
        self.check()?;
        let mut found = vec![tenant_id];
        for (id, parent, self_managed) in TREE {
            if parent.is_some_and(|p| found.contains(&p)) && (across_barriers || !self_managed) {
                found.push(id);
            }
        }
        Ok(found)
    }

    async fn lineage(&self, tenant_id: Uuid) -> Result<Vec<Uuid>, PortError> {
        self.check()?;
        Ok(match tenant_id {
            ENGINEERING | SCIENCES => vec![tenant_id, NORTH],
            other => vec![other],
        })
    }

    async fn members_of(&self, group_id: Uuid) -> Result<Vec<Uuid>, PortError> {
        self.check()?;
        Ok(if group_id == STUDENTS {
            vec![USER]
        } else {
            Vec::new()
        })
    }

    async fn account_of(&self, tenant_id: Uuid) -> Result<Uuid, PortError> {
        self.check()?;
        Ok(match tenant_id {
            ENGINEERING | SCIENCES => NORTH,
            other => other,
        })
    }

    async fn root(&self) -> Result<Uuid, PortError> {
        self.check()?;
        Ok(ROOT)
    }

    async fn describe(&self, tenant_ids: &[Uuid]) -> Result<Vec<TenantNode>, PortError> {
        self.check()?;
        Ok(TREE
            .iter()
            .filter(|(id, _, _)| tenant_ids.contains(id))
            .map(|(id, parent, _)| TenantNode {
                id: *id,
                name: format!("tenant {id}"),
                parent_id: *parent,
                tenant_type: None,
            })
            .collect())
    }

    async fn groups_of(&self, user_id: Uuid) -> Result<Vec<MyGroup>, PortError> {
        self.check()?;
        Ok(if user_id == USER {
            vec![MyGroup {
                id: STUDENTS,
                name: "Students".to_owned(),
                parent_id: None,
                tenant_id: NORTH,
            }]
        } else {
            Vec::new()
        })
    }

    async fn group_tenant(&self, group_id: Uuid) -> Result<Option<Uuid>, PortError> {
        self.check()?;
        Ok(match group_id {
            STUDENTS => Some(NORTH),
            SOUTH_GROUP => Some(SOUTH),
            _ => None,
        })
    }

    async fn collection_tenant(&self, group_id: Uuid) -> Result<Option<Uuid>, PortError> {
        self.check()?;
        Ok(match group_id {
            COUNCIL | BOARD => Some(NORTH),
            SOUTH_COLLECTION => Some(SOUTH),
            _ => None,
        })
    }
}

#[derive(Default)]
pub struct FakeStore(Mutex<Vec<RoleAssignment>>);

impl FakeStore {
    pub fn with(assignments: &[(Role, Uuid, PrincipalKind, Uuid)]) -> Self {
        let rows = assignments
            .iter()
            .map(|(role, tenant_id, principal_kind, principal_id)| {
                row(NewRoleAssignment {
                    tenant_id: *tenant_id,
                    role: *role,
                    principal_kind: *principal_kind,
                    principal_id: *principal_id,
                    collection_id: None,
                })
            })
            .collect();
        Self(Mutex::new(rows))
    }

    /// `USER` manages the elections of the collections, each at a tenant.
    pub fn managing(limits: &[(Uuid, Option<Uuid>)]) -> Self {
        let rows = limits
            .iter()
            .map(|(tenant_id, collection_id)| {
                row(NewRoleAssignment {
                    tenant_id: *tenant_id,
                    role: Role::ElectionManager,
                    principal_kind: PrincipalKind::User,
                    principal_id: USER,
                    collection_id: *collection_id,
                })
            })
            .collect();
        Self(Mutex::new(rows))
    }
}

fn row(new: NewRoleAssignment) -> RoleAssignment {
    RoleAssignment {
        id: Uuid::new_v4(),
        tenant_id: new.tenant_id,
        role: new.role,
        principal_kind: new.principal_kind,
        principal_id: new.principal_id,
        collection_id: new.collection_id,
        assigned_by: Uuid::nil(),
        assigned_at: DateTime::<Utc>::UNIX_EPOCH,
    }
}

fn visible(scope: &AccessScope, tenant: Uuid) -> bool {
    scope.is_unconstrained() || scope.contains_uuid(OWNER_TENANT_ID, tenant)
}

#[async_trait]
impl AssignmentStore for FakeStore {
    async fn held_by(
        &self,
        user_id: Uuid,
        group_ids: &[Uuid],
    ) -> Result<Vec<RoleAssignment>, PortError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .iter()
            .filter(|a| match a.principal_kind {
                PrincipalKind::User => a.principal_id == user_id,
                PrincipalKind::Group => group_ids.contains(&a.principal_id),
            })
            .cloned()
            .collect())
    }

    async fn list(
        &self,
        scope: &AccessScope,
        tenant_id: Option<Uuid>,
    ) -> Result<Vec<RoleAssignment>, PortError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .iter()
            .filter(|a| visible(scope, a.tenant_id))
            .filter(|a| tenant_id.is_none_or(|t| t == a.tenant_id))
            .cloned()
            .collect())
    }

    async fn insert(
        &self,
        _scope: &AccessScope,
        assignment: NewRoleAssignment,
        _assigned_by: Uuid,
    ) -> Result<RoleAssignment, PortError> {
        let stored = row(assignment);
        self.0.lock().unwrap().push(stored.clone());
        Ok(stored)
    }

    async fn delete(&self, scope: &AccessScope, id: Uuid) -> Result<bool, PortError> {
        let mut rows = self.0.lock().unwrap();
        let before = rows.len();
        rows.retain(|a| a.id != id || !visible(scope, a.tenant_id));
        Ok(rows.len() < before)
    }
}
