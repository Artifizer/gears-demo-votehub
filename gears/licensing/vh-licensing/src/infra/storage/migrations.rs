//! Migrations of Licensing (PostgreSQL and SQLite).

use sea_orm_migration::prelude::*;

/// The gear's migrations.
pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(CreateAccountPlans),
            Box::new(CreateUsage),
            Box::new(AddEdits),
        ]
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
    Revision,
    LastAdminEdit,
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

/// What edits by product administrators need: a count of the changes and the key of the
/// last edit (docs/arch/product-administration.md §3.4). `SQLite` adds one column at a time.
struct AddEdits;

impl MigrationName for AddEdits {
    fn name(&self) -> &'static str {
        "m0003_vh_licensing_edits"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for AddEdits {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        use VhLicensingAccountPlans as T;
        let mut revision = ColumnDef::new(T::Revision);
        revision.big_integer().not_null().default(0);
        let mut last_edit = ColumnDef::new(T::LastAdminEdit);
        last_edit.uuid().null();
        for column in [revision, last_edit] {
            manager
                .alter_table(Table::alter().table(T::Table).add_column(column).to_owned())
                .await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        use VhLicensingAccountPlans as T;
        for column in [T::Revision, T::LastAdminEdit] {
            manager
                .alter_table(
                    Table::alter()
                        .table(T::Table)
                        .drop_column(column)
                        .to_owned(),
                )
                .await?;
        }
        Ok(())
    }
}

/// `vh_licensing_usage` and `vh_licensing_active_elections`.
struct CreateUsage;

impl MigrationName for CreateUsage {
    fn name(&self) -> &'static str {
        "m0002_vh_licensing_usage"
    }
}

#[derive(DeriveIden)]
enum VhLicensingUsage {
    Table,
    OwnerTenantId,
    ActiveElections,
}

#[derive(DeriveIden)]
enum VhLicensingActiveElections {
    Table,
    ElectionId,
    OwnerTenantId,
    AllocatedAt,
}

#[async_trait::async_trait]
impl MigrationTrait for CreateUsage {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        use VhLicensingActiveElections as A;
        use VhLicensingUsage as U;
        manager
            .create_table(
                Table::create()
                    .table(U::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(U::OwnerTenantId)
                            .uuid()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(U::ActiveElections).big_integer().not_null())
                    .to_owned(),
            )
            .await?;
        manager
            .create_table(
                Table::create()
                    .table(A::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(A::ElectionId)
                            .uuid()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(A::OwnerTenantId).uuid().not_null())
                    .col(
                        ColumnDef::new(A::AllocatedAt)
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
                    .table(VhLicensingActiveElections::Table)
                    .if_exists()
                    .to_owned(),
            )
            .await?;
        manager
            .drop_table(
                Table::drop()
                    .table(VhLicensingUsage::Table)
                    .if_exists()
                    .to_owned(),
            )
            .await
    }
}
