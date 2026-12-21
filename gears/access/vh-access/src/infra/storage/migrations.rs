//! Migrations of the Access gear (PostgreSQL and SQLite).

use sea_orm_migration::prelude::*;

/// The gear's migrations.
pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![Box::new(CreateRoleAssignments)]
    }
}

/// `vh_access_role_assignments`.
struct CreateRoleAssignments;

impl MigrationName for CreateRoleAssignments {
    fn name(&self) -> &'static str {
        "m0001_vh_access_role_assignments"
    }
}

#[derive(DeriveIden)]
enum VhAccessRoleAssignments {
    Table,
    Id,
    OwnerTenantId,
    Role,
    PrincipalKind,
    PrincipalId,
    AssignedBy,
    AssignedAt,
}

#[async_trait::async_trait]
impl MigrationTrait for CreateRoleAssignments {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        use VhAccessRoleAssignments as T;
        manager
            .create_table(
                Table::create()
                    .table(T::Table)
                    .if_not_exists()
                    .col(ColumnDef::new(T::Id).uuid().not_null().primary_key())
                    .col(ColumnDef::new(T::OwnerTenantId).uuid().not_null())
                    .col(ColumnDef::new(T::Role).string_len(32).not_null())
                    .col(ColumnDef::new(T::PrincipalKind).string_len(8).not_null())
                    .col(ColumnDef::new(T::PrincipalId).uuid().not_null())
                    .col(ColumnDef::new(T::AssignedBy).uuid().not_null())
                    .col(
                        ColumnDef::new(T::AssignedAt)
                            .timestamp_with_time_zone()
                            .not_null(),
                    )
                    .to_owned(),
            )
            .await?;
        // One row per fact; its prefix serves the decision's lookup by principal.
        manager
            .create_index(
                Index::create()
                    .name("uq_vh_access_role_assignments")
                    .table(T::Table)
                    .col(T::PrincipalId)
                    .col(T::PrincipalKind)
                    .col(T::OwnerTenantId)
                    .col(T::Role)
                    .unique()
                    .if_not_exists()
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_vh_access_role_assignments_tenant")
                    .table(T::Table)
                    .col(T::OwnerTenantId)
                    .if_not_exists()
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(VhAccessRoleAssignments::Table)
                    .if_exists()
                    .to_owned(),
            )
            .await
    }
}
