//! Migrations of the Ballot Box gear (PostgreSQL and SQLite): its own tables, then those
//! of the transactional outbox and of its producer registration at Event Broker.

use sea_orm_migration::prelude::*;

/// The gear's migrations.
pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        let mut all: Vec<Box<dyn MigrationTrait>> =
            vec![Box::new(CreateBallots), Box::new(CreatePending)];
        all.extend(toolkit_db::outbox::outbox_migrations());
        all.extend(event_broker_sdk::producer_registration_migrations());
        all
    }
}

/// The tables of [`super::entity`].
struct CreateBallots;

impl MigrationName for CreateBallots {
    fn name(&self) -> &'static str {
        "m0001_vh_ballot_box"
    }
}

#[derive(DeriveIden)]
enum VhBallotBoxParticipations {
    Table,
    Id,
    OwnerTenantId,
    ElectionId,
    VoterId,
    AcceptedOn,
    AcceptedAt,
}

#[derive(DeriveIden)]
enum VhBallotBoxBallotsOpen {
    Table,
    Id,
    OwnerTenantId,
    ElectionId,
    VoterId,
    ChoicesJson,
}

#[derive(DeriveIden)]
enum VhBallotBoxBallotsSealed {
    Table,
    Id,
    OwnerTenantId,
    ElectionId,
    ChoicesJson,
}

#[derive(DeriveIden)]
enum VhBallotBoxVoterCounters {
    Table,
    ElectionId,
    OwnerTenantId,
    Accepted,
    VoterLimit,
}

async fn create_participations(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    use VhBallotBoxParticipations as T;
    manager
        .create_table(
            Table::create()
                .table(T::Table)
                .if_not_exists()
                .col(ColumnDef::new(T::Id).uuid().not_null().primary_key())
                .col(ColumnDef::new(T::OwnerTenantId).uuid().not_null())
                .col(ColumnDef::new(T::ElectionId).uuid().not_null())
                .col(ColumnDef::new(T::VoterId).uuid().not_null())
                .col(ColumnDef::new(T::AcceptedOn).date().not_null())
                .col(
                    ColumnDef::new(T::AcceptedAt)
                        .timestamp_with_time_zone()
                        .null(),
                )
                .to_owned(),
        )
        .await?;
    // One ballot per voter and election, whatever the requests race for (VH-VOT-001).
    manager
        .create_index(
            Index::create()
                .name("ux_vh_ballot_box_participations_voter")
                .table(T::Table)
                .col(T::ElectionId)
                .col(T::VoterId)
                .unique()
                .if_not_exists()
                .to_owned(),
        )
        .await?;
    manager
        .create_index(
            Index::create()
                .name("ix_vh_ballot_box_participations_day")
                .table(T::Table)
                .col(T::VoterId)
                .col(T::AcceptedOn)
                .if_not_exists()
                .to_owned(),
        )
        .await
}

async fn create_open_ballots(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    use VhBallotBoxBallotsOpen as T;
    manager
        .create_table(
            Table::create()
                .table(T::Table)
                .if_not_exists()
                .col(ColumnDef::new(T::Id).uuid().not_null().primary_key())
                .col(ColumnDef::new(T::OwnerTenantId).uuid().not_null())
                .col(ColumnDef::new(T::ElectionId).uuid().not_null())
                .col(ColumnDef::new(T::VoterId).uuid().not_null())
                .col(ColumnDef::new(T::ChoicesJson).text().not_null())
                .to_owned(),
        )
        .await?;
    manager
        .create_index(
            Index::create()
                .name("ux_vh_ballot_box_ballots_open_voter")
                .table(T::Table)
                .col(T::ElectionId)
                .col(T::VoterId)
                .unique()
                .if_not_exists()
                .to_owned(),
        )
        .await
}

async fn create_sealed_ballots(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    use VhBallotBoxBallotsSealed as T;
    manager
        .create_table(
            Table::create()
                .table(T::Table)
                .if_not_exists()
                .col(ColumnDef::new(T::Id).uuid().not_null().primary_key())
                .col(ColumnDef::new(T::OwnerTenantId).uuid().not_null())
                .col(ColumnDef::new(T::ElectionId).uuid().not_null())
                .col(ColumnDef::new(T::ChoicesJson).text().not_null())
                .to_owned(),
        )
        .await?;
    manager
        .create_index(
            Index::create()
                .name("ix_vh_ballot_box_ballots_sealed_election")
                .table(T::Table)
                .col(T::ElectionId)
                .col(T::Id)
                .if_not_exists()
                .to_owned(),
        )
        .await
}

async fn create_voter_counters(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    use VhBallotBoxVoterCounters as T;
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
                .col(ColumnDef::new(T::Accepted).big_integer().not_null())
                .col(ColumnDef::new(T::VoterLimit).big_integer().null())
                .to_owned(),
        )
        .await
}

async fn drop_table(manager: &SchemaManager<'_>, table: impl IntoTableRef) -> Result<(), DbErr> {
    manager
        .drop_table(Table::drop().table(table).if_exists().to_owned())
        .await
}

#[async_trait::async_trait]
impl MigrationTrait for CreateBallots {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        create_participations(manager).await?;
        create_open_ballots(manager).await?;
        create_sealed_ballots(manager).await?;
        create_voter_counters(manager).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        drop_table(manager, VhBallotBoxVoterCounters::Table).await?;
        drop_table(manager, VhBallotBoxBallotsSealed::Table).await?;
        drop_table(manager, VhBallotBoxBallotsOpen::Table).await?;
        drop_table(manager, VhBallotBoxParticipations::Table).await
    }
}

#[derive(DeriveIden)]
enum VhBallotBoxBallotsPending {
    Table,
    Id,
    OwnerTenantId,
    ElectionId,
    ChoicesSealed,
}

/// Encrypted ballots of running elections (ADR-0006). Ballots stored before are written
/// anew in random order, because each was written together with its participation.
struct CreatePending;

impl MigrationName for CreatePending {
    fn name(&self) -> &'static str {
        "m0002_vh_ballot_box_pending"
    }
}

/// Every sealed ballot leaves its transaction and its place in the table.
const MIX_STORED: [&str; 4] = [
    "CREATE TABLE vh_ballot_box_mixing AS \
     SELECT id, owner_tenant_id, election_id, choices_json FROM vh_ballot_box_ballots_sealed",
    "DELETE FROM vh_ballot_box_ballots_sealed",
    "INSERT INTO vh_ballot_box_ballots_sealed (id, owner_tenant_id, election_id, choices_json) \
     SELECT id, owner_tenant_id, election_id, choices_json FROM vh_ballot_box_mixing \
     ORDER BY random()",
    "DROP TABLE vh_ballot_box_mixing",
];

#[async_trait::async_trait]
impl MigrationTrait for CreatePending {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        use VhBallotBoxBallotsPending as T;
        manager
            .create_table(
                Table::create()
                    .table(T::Table)
                    .if_not_exists()
                    .col(ColumnDef::new(T::Id).uuid().not_null().primary_key())
                    .col(ColumnDef::new(T::OwnerTenantId).uuid().not_null())
                    .col(ColumnDef::new(T::ElectionId).uuid().not_null())
                    .col(ColumnDef::new(T::ChoicesSealed).binary().not_null())
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("ix_vh_ballot_box_ballots_pending_election")
                    .table(T::Table)
                    .col(T::ElectionId)
                    .if_not_exists()
                    .to_owned(),
            )
            .await?;
        for statement in MIX_STORED {
            manager
                .get_connection()
                .execute_unprepared(statement)
                .await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        drop_table(manager, VhBallotBoxBallotsPending::Table).await
    }
}
