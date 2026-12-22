//! Migrations of the Notification Manager gear (PostgreSQL and SQLite): its own tables and
//! the consumer offsets of Event Broker's SDK. The SDK gives the offsets table as SQL that
//! is tested on `SQLite` only; here it holds the SDK's UTC timestamps on PostgreSQL too.
//!
//! The gear publishes nothing, so it has no outbox.

use sea_orm_migration::prelude::*;

/// The gear's migrations.
pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![Box::new(CreateNotifications)]
    }
}

/// The tables of [`super::entity`] and the consumer offsets.
struct CreateNotifications;

impl MigrationName for CreateNotifications {
    fn name(&self) -> &'static str {
        "m0001_vh_notifications"
    }
}

#[derive(DeriveIden)]
enum VhNotificationsWebhooks {
    Table,
    Id,
    OwnerTenantId,
    Revision,
    Name,
    Url,
    EventTypesJson,
    Enabled,
    CredentialRef,
    CreatedAt,
    LastAdminEdit,
}

#[derive(DeriveIden)]
enum VhNotificationsDeliveries {
    Table,
    Id,
    OwnerTenantId,
    Revision,
    WebhookId,
    WebhookName,
    EventType,
    EventId,
    ElectionId,
    Test,
    Body,
    Status,
    Attempts,
    ResponseStatus,
    HistoryJson,
    LastAttemptAt,
    NextAttemptAt,
    CreatedAt,
}

#[derive(DeriveIden)]
enum VhNotificationsMessages {
    Table,
    Id,
    OwnerTenantId,
    Revision,
    EventId,
    RecipientId,
    Template,
    ElectionId,
    Title,
    ClosesAt,
    Status,
    Attempts,
    Error,
    DueAt,
    SentAt,
    CreatedAt,
}

#[derive(DeriveIden)]
enum VhNotificationsProcessedEvents {
    Table,
    EventId,
    ProcessedAt,
}

#[derive(DeriveIden)]
enum VhNotificationsConsumerGroups {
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

async fn create_webhooks(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    use VhNotificationsWebhooks as T;
    manager
        .create_table(
            Table::create()
                .table(T::Table)
                .if_not_exists()
                .col(ColumnDef::new(T::Id).uuid().not_null().primary_key())
                .col(ColumnDef::new(T::OwnerTenantId).uuid().not_null())
                .col(ColumnDef::new(T::Revision).big_integer().not_null())
                .col(ColumnDef::new(T::Name).string().not_null())
                .col(ColumnDef::new(T::Url).text().not_null())
                .col(ColumnDef::new(T::EventTypesJson).text().not_null())
                .col(ColumnDef::new(T::Enabled).boolean().not_null())
                .col(ColumnDef::new(T::CredentialRef).string())
                .col(
                    ColumnDef::new(T::CreatedAt)
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .col(ColumnDef::new(T::LastAdminEdit).uuid())
                .to_owned(),
        )
        .await
}

async fn create_deliveries(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    use VhNotificationsDeliveries as T;
    manager
        .create_table(
            Table::create()
                .table(T::Table)
                .if_not_exists()
                .col(ColumnDef::new(T::Id).uuid().not_null().primary_key())
                .col(ColumnDef::new(T::OwnerTenantId).uuid().not_null())
                .col(ColumnDef::new(T::Revision).big_integer().not_null())
                .col(ColumnDef::new(T::WebhookId).uuid().not_null())
                .col(ColumnDef::new(T::WebhookName).string().not_null())
                .col(ColumnDef::new(T::EventType).string().not_null())
                .col(ColumnDef::new(T::EventId).uuid().not_null())
                .col(ColumnDef::new(T::ElectionId).uuid())
                .col(ColumnDef::new(T::Test).boolean().not_null())
                .col(ColumnDef::new(T::Body).text().not_null())
                .col(ColumnDef::new(T::Status).string().not_null())
                .col(ColumnDef::new(T::Attempts).big_integer().not_null())
                .col(ColumnDef::new(T::ResponseStatus).integer())
                .col(ColumnDef::new(T::HistoryJson).text().not_null())
                .col(ColumnDef::new(T::LastAttemptAt).timestamp_with_time_zone())
                .col(ColumnDef::new(T::NextAttemptAt).timestamp_with_time_zone())
                .col(
                    ColumnDef::new(T::CreatedAt)
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .to_owned(),
        )
        .await
}

async fn create_messages(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    use VhNotificationsMessages as T;
    manager
        .create_table(
            Table::create()
                .table(T::Table)
                .if_not_exists()
                .col(ColumnDef::new(T::Id).uuid().not_null().primary_key())
                .col(ColumnDef::new(T::OwnerTenantId).uuid().not_null())
                .col(ColumnDef::new(T::Revision).big_integer().not_null())
                .col(ColumnDef::new(T::EventId).uuid().not_null())
                .col(ColumnDef::new(T::RecipientId).uuid().not_null())
                .col(ColumnDef::new(T::Template).string().not_null())
                .col(ColumnDef::new(T::ElectionId).uuid().not_null())
                .col(ColumnDef::new(T::Title).text().not_null())
                .col(
                    ColumnDef::new(T::ClosesAt)
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .col(ColumnDef::new(T::Status).string().not_null())
                .col(ColumnDef::new(T::Attempts).big_integer().not_null())
                .col(ColumnDef::new(T::Error).text())
                .col(ColumnDef::new(T::DueAt).timestamp_with_time_zone())
                .col(ColumnDef::new(T::SentAt).timestamp_with_time_zone())
                .col(
                    ColumnDef::new(T::CreatedAt)
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .to_owned(),
        )
        .await
}

async fn create_processed_events(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    use VhNotificationsProcessedEvents as T;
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
    use VhNotificationsConsumerGroups as T;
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

async fn create_index(
    manager: &SchemaManager<'_>,
    index: &mut IndexCreateStatement,
) -> Result<(), DbErr> {
    manager.create_index(index.if_not_exists().to_owned()).await
}

/// The queues are read by what is due; an event leads to each row once.
async fn create_indexes(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    use VhNotificationsDeliveries as D;
    use VhNotificationsMessages as M;
    use VhNotificationsWebhooks as W;
    create_index(
        manager,
        Index::create()
            .name("ix_vh_notifications_webhooks_tenant")
            .table(W::Table)
            .col(W::OwnerTenantId),
    )
    .await?;
    create_index(
        manager,
        Index::create()
            .name("ix_vh_notifications_deliveries_due")
            .table(D::Table)
            .col(D::Status)
            .col(D::NextAttemptAt),
    )
    .await?;
    create_index(
        manager,
        Index::create()
            .name("ux_vh_notifications_deliveries_event")
            .unique()
            .table(D::Table)
            .col(D::WebhookId)
            .col(D::EventId),
    )
    .await?;
    create_index(
        manager,
        Index::create()
            .name("ix_vh_notifications_messages_due")
            .table(M::Table)
            .col(M::Status)
            .col(M::DueAt),
    )
    .await?;
    create_index(
        manager,
        Index::create()
            .name("ix_vh_notifications_messages_election")
            .table(M::Table)
            .col(M::ElectionId),
    )
    .await?;
    create_index(
        manager,
        Index::create()
            .name("ux_vh_notifications_messages_event")
            .unique()
            .table(M::Table)
            .col(M::EventId)
            .col(M::RecipientId)
            .col(M::Template),
    )
    .await
}

#[async_trait::async_trait]
impl MigrationTrait for CreateNotifications {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        create_webhooks(manager).await?;
        create_deliveries(manager).await?;
        create_messages(manager).await?;
        create_processed_events(manager).await?;
        create_consumer_groups(manager).await?;
        create_consumer_offsets(manager).await?;
        create_indexes(manager).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        drop_table(manager, EvbkConsumerOffsets::Table).await?;
        drop_table(manager, VhNotificationsConsumerGroups::Table).await?;
        drop_table(manager, VhNotificationsProcessedEvents::Table).await?;
        drop_table(manager, VhNotificationsMessages::Table).await?;
        drop_table(manager, VhNotificationsDeliveries::Table).await?;
        drop_table(manager, VhNotificationsWebhooks::Table).await?;
        Ok(())
    }
}

async fn drop_table(manager: &SchemaManager<'_>, table: impl IntoTableRef) -> Result<(), DbErr> {
    manager
        .drop_table(Table::drop().table(table).if_exists().to_owned())
        .await
}
