//! Migrations of the Election Manager gear (PostgreSQL and SQLite): its own tables, then
//! those of the transactional outbox and of its producer registration at Event Broker.

use sea_orm_migration::prelude::*;

/// The gear's migrations.
pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        let mut all: Vec<Box<dyn MigrationTrait>> =
            vec![Box::new(CreateElections), Box::new(AddAdminEdit)];
        all.extend(toolkit_db::outbox::outbox_migrations());
        all.extend(event_broker_sdk::producer_registration_migrations());
        all.push(Box::new(AddRequired));
        all.push(Box::new(AddKind));
        all.push(Box::new(AddQuestionDescription));
        all
    }
}

/// The tables of [`super::entity`].
struct CreateElections;

impl MigrationName for CreateElections {
    fn name(&self) -> &'static str {
        "m0001_vh_elections"
    }
}

/// The key of the last edit by a product administrator
/// (docs/arch/product-administration.md §3.4).
struct AddAdminEdit;

impl MigrationName for AddAdminEdit {
    fn name(&self) -> &'static str {
        "m0002_vh_elections_admin_edit"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for AddAdminEdit {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        use VhElectionsElections as T;
        manager
            .alter_table(
                Table::alter()
                    .table(T::Table)
                    .add_column(ColumnDef::new(T::LastAdminEdit).uuid().null())
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        use VhElectionsElections as T;
        manager
            .alter_table(
                Table::alter()
                    .table(T::Table)
                    .drop_column(T::LastAdminEdit)
                    .to_owned(),
            )
            .await
    }
}

/// Whether a question must be answered. Every question had to be before.
struct AddRequired;

impl MigrationName for AddRequired {
    fn name(&self) -> &'static str {
        "m0003_vh_elections_required"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for AddRequired {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        use VhElectionsQuestions as T;
        manager
            .alter_table(
                Table::alter()
                    .table(T::Table)
                    .add_column(
                        ColumnDef::new(T::Required)
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        use VhElectionsQuestions as T;
        manager
            .alter_table(
                Table::alter()
                    .table(T::Table)
                    .drop_column(T::Required)
                    .to_owned(),
            )
            .await
    }
}

/// The Markdown text under a question.
struct AddQuestionDescription;

impl MigrationName for AddQuestionDescription {
    fn name(&self) -> &'static str {
        "m0005_vh_elections_question_description"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for AddQuestionDescription {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        use VhElectionsQuestions as T;
        manager
            .alter_table(
                Table::alter()
                    .table(T::Table)
                    .add_column(ColumnDef::new(T::Description).text().not_null().default(""))
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        use VhElectionsQuestions as T;
        manager
            .alter_table(
                Table::alter()
                    .table(T::Table)
                    .drop_column(T::Description)
                    .to_owned(),
            )
            .await
    }
}

/// Election, poll or survey (ADR-0019). Everything was an election before.
struct AddKind;

impl MigrationName for AddKind {
    fn name(&self) -> &'static str {
        "m0004_vh_elections_kind"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for AddKind {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        use VhElectionsElections as T;
        manager
            .alter_table(
                Table::alter()
                    .table(T::Table)
                    .add_column(
                        ColumnDef::new(T::Kind)
                            .string_len(16)
                            .not_null()
                            .default("election"),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        use VhElectionsElections as T;
        manager
            .alter_table(
                Table::alter()
                    .table(T::Table)
                    .drop_column(T::Kind)
                    .to_owned(),
            )
            .await
    }
}

#[derive(DeriveIden)]
enum VhElectionsElections {
    Table,
    Id,
    OwnerTenantId,
    CollectionGroupId,
    Title,
    Description,
    Status,
    Secrecy,
    OpensAt,
    ClosesAt,
    QuorumKind,
    QuorumValue,
    ResultsVisibility,
    VoterLimit,
    EligibleCount,
    UnitHeld,
    Revision,
    CreatedAt,
    UpdatedAt,
    ReleasedAt,
    ReleasedBy,
    LastAdminEdit,
    Kind,
}

#[derive(DeriveIden)]
enum VhElectionsQuestions {
    Table,
    Id,
    OwnerTenantId,
    ElectionId,
    Position,
    Title,
    MethodType,
    MethodConfig,
    Required,
    Description,
}

#[derive(DeriveIden)]
enum VhElectionsOptions {
    Table,
    Id,
    OwnerTenantId,
    ElectionId,
    QuestionId,
    Position,
    Label,
}

#[derive(DeriveIden)]
enum VhElectionsEligibleGroups {
    Table,
    ElectionId,
    GroupId,
    OwnerTenantId,
    IncludeSubgroups,
}

#[derive(DeriveIden)]
enum VhElectionsEligibilitySnapshot {
    Table,
    ElectionId,
    UserId,
    OwnerTenantId,
}

async fn create_elections(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    use VhElectionsElections as T;
    manager
        .create_table(
            Table::create()
                .table(T::Table)
                .if_not_exists()
                .col(ColumnDef::new(T::Id).uuid().not_null().primary_key())
                .col(ColumnDef::new(T::OwnerTenantId).uuid().not_null())
                .col(ColumnDef::new(T::CollectionGroupId).uuid().null())
                .col(ColumnDef::new(T::Title).text().not_null())
                .col(ColumnDef::new(T::Description).text().not_null())
                .col(ColumnDef::new(T::Status).string_len(16).not_null())
                .col(ColumnDef::new(T::Secrecy).string_len(16).not_null())
                .col(
                    ColumnDef::new(T::OpensAt)
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .col(
                    ColumnDef::new(T::ClosesAt)
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .col(ColumnDef::new(T::QuorumKind).string_len(16).not_null())
                .col(ColumnDef::new(T::QuorumValue).big_integer().null())
                .col(
                    ColumnDef::new(T::ResultsVisibility)
                        .string_len(16)
                        .not_null(),
                )
                .col(ColumnDef::new(T::VoterLimit).big_integer().null())
                .col(ColumnDef::new(T::EligibleCount).big_integer().null())
                .col(ColumnDef::new(T::UnitHeld).boolean().not_null())
                .col(ColumnDef::new(T::Revision).big_integer().not_null())
                .col(
                    ColumnDef::new(T::CreatedAt)
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .col(
                    ColumnDef::new(T::UpdatedAt)
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .col(
                    ColumnDef::new(T::ReleasedAt)
                        .timestamp_with_time_zone()
                        .null(),
                )
                .col(ColumnDef::new(T::ReleasedBy).uuid().null())
                .to_owned(),
        )
        .await
}

async fn create_questions(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    use VhElectionsQuestions as T;
    manager
        .create_table(
            Table::create()
                .table(T::Table)
                .if_not_exists()
                .col(ColumnDef::new(T::Id).uuid().not_null().primary_key())
                .col(ColumnDef::new(T::OwnerTenantId).uuid().not_null())
                .col(ColumnDef::new(T::ElectionId).uuid().not_null())
                .col(ColumnDef::new(T::Position).integer().not_null())
                .col(ColumnDef::new(T::Title).text().not_null())
                .col(ColumnDef::new(T::MethodType).string_len(255).not_null())
                .col(ColumnDef::new(T::MethodConfig).text().not_null())
                .to_owned(),
        )
        .await
}

async fn create_options(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    use VhElectionsOptions as T;
    manager
        .create_table(
            Table::create()
                .table(T::Table)
                .if_not_exists()
                .col(ColumnDef::new(T::Id).uuid().not_null().primary_key())
                .col(ColumnDef::new(T::OwnerTenantId).uuid().not_null())
                .col(ColumnDef::new(T::ElectionId).uuid().not_null())
                .col(ColumnDef::new(T::QuestionId).uuid().not_null())
                .col(ColumnDef::new(T::Position).integer().not_null())
                .col(ColumnDef::new(T::Label).text().not_null())
                .to_owned(),
        )
        .await
}

async fn create_eligible_groups(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    use VhElectionsEligibleGroups as T;
    manager
        .create_table(
            Table::create()
                .table(T::Table)
                .if_not_exists()
                .col(ColumnDef::new(T::ElectionId).uuid().not_null())
                .col(ColumnDef::new(T::GroupId).uuid().not_null())
                .col(ColumnDef::new(T::OwnerTenantId).uuid().not_null())
                .col(ColumnDef::new(T::IncludeSubgroups).boolean().not_null())
                .primary_key(Index::create().col(T::ElectionId).col(T::GroupId))
                .to_owned(),
        )
        .await
}

async fn create_eligibility_snapshot(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    use VhElectionsEligibilitySnapshot as T;
    manager
        .create_table(
            Table::create()
                .table(T::Table)
                .if_not_exists()
                .col(ColumnDef::new(T::ElectionId).uuid().not_null())
                .col(ColumnDef::new(T::UserId).uuid().not_null())
                .col(ColumnDef::new(T::OwnerTenantId).uuid().not_null())
                .primary_key(Index::create().col(T::ElectionId).col(T::UserId))
                .to_owned(),
        )
        .await
}

async fn create_index(
    manager: &SchemaManager<'_>,
    name: &str,
    table: impl IntoTableRef,
    columns: &[&str],
) -> Result<(), DbErr> {
    let mut index = Index::create();
    index.name(name).table(table).if_not_exists();
    for column in columns {
        index.col(Alias::new(*column));
    }
    manager.create_index(index).await
}

#[async_trait::async_trait]
impl MigrationTrait for CreateElections {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        create_elections(manager).await?;
        create_questions(manager).await?;
        create_options(manager).await?;
        create_eligible_groups(manager).await?;
        create_eligibility_snapshot(manager).await?;
        create_index(
            manager,
            "ix_vh_elections_elections_tenant",
            VhElectionsElections::Table,
            &["owner_tenant_id", "opens_at"],
        )
        .await?;
        create_index(
            manager,
            "ix_vh_elections_elections_status_opens",
            VhElectionsElections::Table,
            &["status", "opens_at"],
        )
        .await?;
        create_index(
            manager,
            "ix_vh_elections_elections_status_closes",
            VhElectionsElections::Table,
            &["status", "closes_at"],
        )
        .await?;
        create_index(
            manager,
            "ix_vh_elections_questions_election",
            VhElectionsQuestions::Table,
            &["election_id"],
        )
        .await?;
        create_index(
            manager,
            "ix_vh_elections_options_election",
            VhElectionsOptions::Table,
            &["election_id"],
        )
        .await?;
        create_index(
            manager,
            "ix_vh_elections_snapshot_user",
            VhElectionsEligibilitySnapshot::Table,
            &["user_id"],
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(VhElectionsEligibilitySnapshot::Table)
                    .if_exists()
                    .to_owned(),
            )
            .await?;
        manager
            .drop_table(
                Table::drop()
                    .table(VhElectionsEligibleGroups::Table)
                    .if_exists()
                    .to_owned(),
            )
            .await?;
        manager
            .drop_table(
                Table::drop()
                    .table(VhElectionsOptions::Table)
                    .if_exists()
                    .to_owned(),
            )
            .await?;
        manager
            .drop_table(
                Table::drop()
                    .table(VhElectionsQuestions::Table)
                    .if_exists()
                    .to_owned(),
            )
            .await?;
        manager
            .drop_table(
                Table::drop()
                    .table(VhElectionsElections::Table)
                    .if_exists()
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
