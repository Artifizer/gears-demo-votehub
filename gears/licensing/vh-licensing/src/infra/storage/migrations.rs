//! Migrations of Licensing (PostgreSQL and SQLite).

use sea_orm_migration::prelude::*;

/// The gear's migrations.
pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![Box::new(CreateAccountPlans)]
    }
}

/// `vh_licensing_account_plans`.
struct CreateAccountPlans;

impl MigrationName for CreateAccountPlans {
    fn name(&self) -> &'static str {
        "m0001_vh_licensing_account_plans"
    }
}

#[derive(DeriveIden)]
enum VhLicensingAccountPlans {
    Table,
    OwnerTenantId,
    Plan,
    Overrides,
    AssignedBy,
    AssignedAt,
}

#[async_trait::async_trait]
impl MigrationTrait for CreateAccountPlans {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        use VhLicensingAccountPlans as T;
        manager
            .create_table(
                Table::create()
                    .table(T::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(T::OwnerTenantId)
                            .uuid()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(T::Plan).string_len(32).not_null())
                    .col(ColumnDef::new(T::Overrides).text().not_null())
                    .col(ColumnDef::new(T::AssignedBy).uuid().not_null())
                    .col(
                        ColumnDef::new(T::AssignedAt)
                            .timestamp_with_time_zone()
                            .not_null(),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(VhLicensingAccountPlans::Table)
                    .if_exists()
                    .to_owned(),
            )
            .await
    }
}
