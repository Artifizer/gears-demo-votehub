//! Migrations of Product Admin.

use sea_orm_migration::prelude::*;

/// The gear's migrations.
pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![Box::new(CreateAudit)]
    }
}

#[derive(DeriveIden)]
enum VhProductAdminAudit {
    Table,
    Id,
    OwnerTenantId,
    At,
    ActorId,
    Action,
    TargetType,
    TargetId,
    TargetLabel,
    PatchJson,
    Version,
    ChangesJson,
    Reason,
    Outcome,
    Error,
    SettledAt,
}

const BY_OUTCOME: &str = "ix_vh_product_admin_audit_outcome";
const BY_TIME: &str = "ix_vh_product_admin_audit_at";

struct CreateAudit;

impl MigrationName for CreateAudit {
    fn name(&self) -> &'static str {
        "m0001_vh_product_admin_audit"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for CreateAudit {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        use VhProductAdminAudit as T;
        let text = |column| ColumnDef::new(column).text().not_null().to_owned();
        let string = |column| ColumnDef::new(column).string().not_null().to_owned();
        let uuid = |column| ColumnDef::new(column).uuid().not_null().to_owned();
        manager
            .create_table(
                Table::create()
                    .table(T::Table)
                    .if_not_exists()
                    .col(ColumnDef::new(T::Id).uuid().not_null().primary_key())
                    .col(uuid(T::OwnerTenantId))
                    .col(ColumnDef::new(T::At).timestamp_with_time_zone().not_null())
                    .col(uuid(T::ActorId))
                    .col(string(T::Action))
                    .col(string(T::TargetType))
                    .col(uuid(T::TargetId))
                    .col(ColumnDef::new(T::TargetLabel).text())
                    .col(text(T::PatchJson))
                    .col(ColumnDef::new(T::Version).big_integer().not_null())
                    .col(text(T::ChangesJson))
                    .col(text(T::Reason))
                    .col(string(T::Outcome))
                    .col(ColumnDef::new(T::Error).text())
                    .col(ColumnDef::new(T::SettledAt).timestamp_with_time_zone())
                    .to_owned(),
            )
            .await?;
        let index = |name: &str, first, second| {
            Index::create()
                .if_not_exists()
                .name(name)
                .table(T::Table)
                .col(first)
                .col(second)
                .to_owned()
        };
        manager
            .create_index(index(BY_OUTCOME, T::Outcome, T::At))
            .await?;
        manager.create_index(index(BY_TIME, T::At, T::Id)).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(VhProductAdminAudit::Table).to_owned())
            .await
    }
}
