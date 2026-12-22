//! Migrations of the Results Engine gear (PostgreSQL and SQLite): its own tables, the
//! consumer offsets of Event Broker's SDK, then the tables of the transactional outbox and
//! of its producer registration.
//!
//! The SDK gives the offsets table as SQL that is tested on `SQLite` only; here it is
//! written so that it holds the SDK's UTC timestamps on PostgreSQL too.

use sea_orm_migration::prelude::*;

/// The gear's migrations.
pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        let mut all: Vec<Box<dyn MigrationTrait>> = vec![Box::new(CreateResults)];
        all.extend(toolkit_db::outbox::outbox_migrations());
        all.extend(event_broker_sdk::producer_registration_migrations());
        all.push(Box::new(AddCollectionAndRequired));
        all
    }
}

/// The tables of [`super::entity`] and the consumer offsets.
struct CreateResults;

impl MigrationName for CreateResults {
    fn name(&self) -> &'static str {
        "m0001_vh_results"
    }
}

#[derive(DeriveIden)]
enum VhResultsFigures {
    Table,
    ElectionId,
    OwnerTenantId,
    CollectionId,
    Revision,
    Phase,
    Secret,
    Live,
    Eligible,
    QuorumVotes,
    Participated,
    Seq,
    PublishedSeq,
    UpdatedAt,
    ClosedAt,
    Matched,
    Participations,
    Ballots,
    Counted,
    ReconciledAt,
    ReleasedAt,
    AnnouncedThrough,
    Announced,
}

#[derive(DeriveIden)]
enum VhResultsTallies {
    Table,
    ElectionId,
    QuestionId,
    OwnerTenantId,
    Position,
    MethodType,
    MethodConfig,
    Required,
    OptionsJson,
    OutcomeJson,
}

#[derive(DeriveIden)]
enum VhResultsTurnoutHours {
    Table,
    ElectionId,
    Hour,
    OwnerTenantId,
    CollectionId,
    Accepted,
}

#[derive(DeriveIden)]
enum VhResultsProcessedEvents {
    Table,
    EventId,
    ProcessedAt,
}

#[derive(DeriveIden)]
enum VhResultsConsumerGroups {
    Table,
    Name,
    GroupId,
}

#[derive(DeriveIden)]
enum EvbkConsumerOffsets {
    Table,
    ConsumerGroupId,
    Topic,
    Partition,
    Offset,
    UpdatedAt,
}

async fn create_figures(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    use VhResultsFigures as T;
    manager
        .create_table(
            Table::create()
                .table(T::Table)
                .if_not_exists()
                .col(
                    ColumnDef::new(T::ElectionId)
                        .uuid()
                        .not_null()
                        .primary_key(),
                )
                .col(ColumnDef::new(T::OwnerTenantId).uuid().not_null())
                .col(ColumnDef::new(T::Revision).big_integer().not_null())
                .col(ColumnDef::new(T::Phase).string().not_null())
                .col(ColumnDef::new(T::Secret).boolean().not_null())
                .col(ColumnDef::new(T::Live).boolean().not_null())
                .col(ColumnDef::new(T::Eligible).big_integer().not_null())
                .col(ColumnDef::new(T::QuorumVotes).big_integer().not_null())
                .col(ColumnDef::new(T::Participated).big_integer().not_null())
                .col(ColumnDef::new(T::Seq).big_integer().not_null())
                .col(ColumnDef::new(T::PublishedSeq).big_integer().not_null())
                .col(
                    ColumnDef::new(T::UpdatedAt)
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .col(
                    ColumnDef::new(T::ClosedAt)
                        .timestamp_with_time_zone()
                        .null(),
                )
                .col(ColumnDef::new(T::Matched).boolean().null())
                .col(ColumnDef::new(T::Participations).big_integer().null())
                .col(ColumnDef::new(T::Ballots).big_integer().null())
                .col(ColumnDef::new(T::Counted).big_integer().null())
                .col(
                    ColumnDef::new(T::ReconciledAt)
                        .timestamp_with_time_zone()
                        .null(),
                )
                .col(
                    ColumnDef::new(T::ReleasedAt)
                        .timestamp_with_time_zone()
                        .null(),
                )
                .col(ColumnDef::new(T::AnnouncedThrough).uuid().null())
                .col(ColumnDef::new(T::Announced).boolean().not_null())
                .to_owned(),
        )
        .await
}

async fn create_tallies(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    use VhResultsTallies as T;
    manager
        .create_table(
            Table::create()
                .table(T::Table)
                .if_not_exists()
                .col(ColumnDef::new(T::ElectionId).uuid().not_null())
                .col(ColumnDef::new(T::QuestionId).uuid().not_null())
                .col(ColumnDef::new(T::OwnerTenantId).uuid().not_null())
                .col(ColumnDef::new(T::Position).integer().not_null())
                .col(ColumnDef::new(T::MethodType).string().not_null())
                .col(ColumnDef::new(T::MethodConfig).text().not_null())
                .col(ColumnDef::new(T::OptionsJson).text().not_null())
                .col(ColumnDef::new(T::OutcomeJson).text().not_null())
                .primary_key(Index::create().col(T::ElectionId).col(T::QuestionId))
                .to_owned(),
        )
        .await
}

async fn create_turnout_hours(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    use VhResultsTurnoutHours as T;
    manager
        .create_table(
            Table::create()
                .table(T::Table)
                .if_not_exists()
                .col(ColumnDef::new(T::ElectionId).uuid().not_null())
                .col(
                    ColumnDef::new(T::Hour)
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .col(ColumnDef::new(T::OwnerTenantId).uuid().not_null())
                .col(ColumnDef::new(T::Accepted).big_integer().not_null())
                .primary_key(Index::create().col(T::ElectionId).col(T::Hour))
                .to_owned(),
        )
        .await
}

async fn create_processed_events(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    use VhResultsProcessedEvents as T;
    manager
        .create_table(
            Table::create()
                .table(T::Table)
                .if_not_exists()
                .col(ColumnDef::new(T::EventId).uuid().not_null().primary_key())
                .col(
                    ColumnDef::new(T::ProcessedAt)
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .to_owned(),
        )
        .await
}

async fn create_consumer_groups(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    use VhResultsConsumerGroups as T;
    manager
        .create_table(
            Table::create()
                .table(T::Table)
                .if_not_exists()
                .col(ColumnDef::new(T::Name).string().not_null().primary_key())
                .col(ColumnDef::new(T::GroupId).uuid().not_null())
                .to_owned(),
        )
        .await
}

async fn create_consumer_offsets(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    use EvbkConsumerOffsets as T;
    manager
        .create_table(
            Table::create()
                .table(T::Table)
                .if_not_exists()
                .col(ColumnDef::new(T::ConsumerGroupId).uuid().not_null())
                .col(ColumnDef::new(T::Topic).string_len(1024).not_null())
                .col(ColumnDef::new(T::Partition).integer().not_null())
                .col(ColumnDef::new(T::Offset).big_integer().not_null())
                .col(
                    ColumnDef::new(T::UpdatedAt)
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .primary_key(
                    Index::create()
                        .col(T::ConsumerGroupId)
                        .col(T::Topic)
                        .col(T::Partition),
                )
                .to_owned(),
        )
        .await
}

#[async_trait::async_trait]
impl MigrationTrait for CreateResults {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        Box::pin(create_figures(manager)).await?;
        create_tallies(manager).await?;
        create_turnout_hours(manager).await?;
        create_processed_events(manager).await?;
        create_consumer_groups(manager).await?;
        create_consumer_offsets(manager).await?;
        // The work of the engine is found by phase.
        manager
            .create_index(
                Index::create()
                    .name("ix_vh_results_figures_phase")
                    .table(VhResultsFigures::Table)
                    .col(VhResultsFigures::Phase)
                    .if_not_exists()
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        drop_table(manager, EvbkConsumerOffsets::Table).await?;
        drop_table(manager, VhResultsConsumerGroups::Table).await?;
        drop_table(manager, VhResultsProcessedEvents::Table).await?;
        drop_table(manager, VhResultsTurnoutHours::Table).await?;
        drop_table(manager, VhResultsTallies::Table).await?;
        drop_table(manager, VhResultsFigures::Table).await?;
        Ok(())
    }
}

/// The election collection of the figures, since a manager may be limited to some
/// collections, and whether every ballot answers a question.
struct AddCollectionAndRequired;

impl MigrationName for AddCollectionAndRequired {
    fn name(&self) -> &'static str {
        "m0002_vh_results_collection_required"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for AddCollectionAndRequired {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        use VhResultsFigures as T;
        manager
            .alter_table(
                Table::alter()
                    .table(T::Table)
                    .add_column(ColumnDef::new(T::CollectionId).uuid())
                    .to_owned(),
            )
            .await?;
        manager
            .alter_table(
                Table::alter()
                    .table(VhResultsTurnoutHours::Table)
                    .add_column(ColumnDef::new(VhResultsTurnoutHours::CollectionId).uuid())
                    .to_owned(),
            )
            .await?;
        manager
            .alter_table(
                Table::alter()
                    .table(VhResultsTallies::Table)
                    .add_column(
                        ColumnDef::new(VhResultsTallies::Required)
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        use VhResultsFigures as T;
        manager
            .alter_table(
                Table::alter()
                    .table(T::Table)
                    .drop_column(T::CollectionId)
                    .to_owned(),
            )
            .await?;
        manager
            .alter_table(
                Table::alter()
                    .table(VhResultsTurnoutHours::Table)
                    .drop_column(VhResultsTurnoutHours::CollectionId)
                    .to_owned(),
            )
            .await?;
        manager
            .alter_table(
                Table::alter()
                    .table(VhResultsTallies::Table)
                    .drop_column(VhResultsTallies::Required)
                    .to_owned(),
            )
            .await
    }
}

async fn drop_table(manager: &SchemaManager<'_>, table: impl IntoTableRef) -> Result<(), DbErr> {
    manager
        .drop_table(Table::drop().table(table).if_exists().to_owned())
        .await
}
