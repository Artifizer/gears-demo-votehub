//! `SeaORM` entities of Ballot Box.

/// `vh_ballot_box_participations`.
pub mod participation {
    use chrono::{DateTime, NaiveDate, Utc};
    use sea_orm::entity::prelude::*;
    use toolkit_db::secure::Scopable;
    use uuid::Uuid;

    /// That a voter voted.
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
    #[sea_orm(table_name = "vh_ballot_box_participations")]
    #[secure(tenant_col = "owner_tenant_id", resource_col = "id", no_owner, no_type)]
    pub struct Model {
        /// Random id; the receipt is made from it.
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: Uuid,
        /// Tenant of the election.
        pub owner_tenant_id: Uuid,
        /// Election id.
        pub election_id: Uuid,
        /// User id.
        pub voter_id: Uuid,
        /// The day (UTC).
        pub accepted_on: NaiveDate,
        /// The time, for open ballots only.
        pub accepted_at: Option<DateTime<Utc>>,
    }

    /// No relations: nothing joins participations and ballots.
    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// `vh_ballot_box_ballots_open`.
pub mod open_ballot {
    use sea_orm::entity::prelude::*;
    use toolkit_db::secure::Scopable;
    use uuid::Uuid;

    /// An open ballot: its voter can look it up again.
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
    #[sea_orm(table_name = "vh_ballot_box_ballots_open")]
    #[secure(tenant_col = "owner_tenant_id", resource_col = "id", no_owner, no_type)]
    pub struct Model {
        /// Random id.
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: Uuid,
        /// Tenant of the election.
        pub owner_tenant_id: Uuid,
        /// Election id.
        pub election_id: Uuid,
        /// User id.
        pub voter_id: Uuid,
        /// The choices as JSON text.
        #[sea_orm(column_type = "Text")]
        pub choices_json: String,
    }

    /// No relations.
    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// `vh_ballot_box_ballots_pending`.
pub mod pending_ballot {
    use sea_orm::entity::prelude::*;
    use toolkit_db::secure::Scopable;
    use uuid::Uuid;

    /// A secret ballot of a running election. The database can tell that it was written
    /// with a participation, so its choices are encrypted.
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
    #[sea_orm(table_name = "vh_ballot_box_ballots_pending")]
    #[secure(tenant_col = "owner_tenant_id", resource_col = "id", no_owner, no_type)]
    pub struct Model {
        /// Random id; the ballot gets another one when it is mixed.
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: Uuid,
        /// Tenant of the election.
        pub owner_tenant_id: Uuid,
        /// Election id.
        pub election_id: Uuid,
        /// The encrypted choices.
        pub choices_sealed: Vec<u8>,
    }

    /// No relations.
    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// `vh_ballot_box_ballots_sealed`.
pub mod sealed_ballot {
    use sea_orm::entity::prelude::*;
    use toolkit_db::secure::Scopable;
    use uuid::Uuid;

    /// A secret ballot of an election that is over, written with all others of the election
    /// in one transaction. Nothing here may lead to its voter: no user, time or sequence
    /// (VH-ANO-010).
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
    #[sea_orm(table_name = "vh_ballot_box_ballots_sealed")]
    #[secure(tenant_col = "owner_tenant_id", resource_col = "id", no_owner, no_type)]
    pub struct Model {
        /// Random id, unrelated to the participation's.
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: Uuid,
        /// Tenant of the election.
        pub owner_tenant_id: Uuid,
        /// Election id.
        pub election_id: Uuid,
        /// The choices as JSON text.
        #[sea_orm(column_type = "Text")]
        pub choices_json: String,
    }

    /// No relations.
    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// `vh_ballot_box_voter_counters`.
pub mod voter_counter {
    use sea_orm::entity::prelude::*;
    use toolkit_db::secure::Scopable;
    use uuid::Uuid;

    /// Ballots accepted in an election.
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
    #[sea_orm(table_name = "vh_ballot_box_voter_counters")]
    #[secure(
        tenant_col = "owner_tenant_id",
        resource_col = "election_id",
        no_owner,
        no_type
    )]
    pub struct Model {
        /// Election id.
        #[sea_orm(primary_key, auto_increment = false)]
        pub election_id: Uuid,
        /// Tenant of the election.
        pub owner_tenant_id: Uuid,
        /// Ballots so far.
        pub accepted: i64,
        /// The limit at the last ballot; none is no limit.
        pub voter_limit: Option<i64>,
    }

    /// No relations.
    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}
