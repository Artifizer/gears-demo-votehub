//! `SeaORM` entities of Results Engine.

/// `vh_results_figures`.
pub mod figures {
    use chrono::{DateTime, Utc};
    use sea_orm::entity::prelude::*;
    use toolkit_db::secure::Scopable;
    use uuid::Uuid;

    /// The figures of an election; counts are never negative.
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
    #[sea_orm(table_name = "vh_results_figures")]
    #[secure(
        tenant_col = "owner_tenant_id",
        resource_col = "election_id",
        no_owner,
        no_type,
        pep_prop(collection_id = "collection_id")
    )]
    #[allow(
        missing_docs,
        clippy::struct_excessive_bools,
        reason = "described in `crate::domain::ports`"
    )]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub election_id: Uuid,
        pub owner_tenant_id: Uuid,
        pub collection_id: Option<Uuid>,
        pub revision: i64,
        pub phase: String,
        pub secret: bool,
        pub live: bool,
        pub eligible: i64,
        pub quorum_votes: i64,
        pub participated: i64,
        pub seq: i64,
        pub published_seq: i64,
        pub updated_at: DateTime<Utc>,
        pub closed_at: Option<DateTime<Utc>>,
        pub matched: Option<bool>,
        pub participations: Option<i64>,
        pub ballots: Option<i64>,
        pub counted: Option<i64>,
        pub reconciled_at: Option<DateTime<Utc>>,
        pub released_at: Option<DateTime<Utc>>,
        pub announced_through: Option<Uuid>,
        pub announced: bool,
    }

    /// No relations.
    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// `vh_results_tallies`.
pub mod tally {
    use sea_orm::entity::prelude::*;
    use toolkit_db::secure::Scopable;
    use uuid::Uuid;

    /// A running tally; the JSON columns are text.
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
    #[sea_orm(table_name = "vh_results_tallies")]
    #[secure(
        tenant_col = "owner_tenant_id",
        resource_col = "election_id",
        no_owner,
        no_type
    )]
    #[allow(missing_docs, reason = "described in `crate::domain::ports`")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub election_id: Uuid,
        #[sea_orm(primary_key, auto_increment = false)]
        pub question_id: Uuid,
        pub owner_tenant_id: Uuid,
        pub position: i32,
        pub method_type: String,
        #[sea_orm(column_type = "Text")]
        pub method_config: String,
        pub required: bool,
        #[sea_orm(column_type = "Text")]
        pub options_json: String,
        #[sea_orm(column_type = "Text")]
        pub outcome_json: String,
    }

    /// No relations.
    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// `vh_results_turnout_hours`.
pub mod hour {
    use chrono::{DateTime, Utc};
    use sea_orm::entity::prelude::*;
    use toolkit_db::secure::Scopable;
    use uuid::Uuid;

    /// Ballots accepted within an hour.
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
    #[sea_orm(table_name = "vh_results_turnout_hours")]
    #[secure(
        tenant_col = "owner_tenant_id",
        resource_col = "election_id",
        no_owner,
        no_type,
        pep_prop(collection_id = "collection_id")
    )]
    #[allow(missing_docs, reason = "described in `crate::domain::ports`")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub election_id: Uuid,
        #[sea_orm(primary_key, auto_increment = false)]
        pub hour: DateTime<Utc>,
        pub owner_tenant_id: Uuid,
        pub collection_id: Option<Uuid>,
        pub accepted: i64,
    }

    /// No relations.
    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// `vh_results_processed_events`.
pub mod processed_event {
    use chrono::{DateTime, Utc};
    use sea_orm::entity::prelude::*;
    use toolkit_db::secure::Scopable;
    use uuid::Uuid;

    /// An applied event. It says nothing about a tenant, so it has no owner.
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
    #[sea_orm(table_name = "vh_results_processed_events")]
    #[secure(unrestricted)]
    #[allow(missing_docs, reason = "described in `crate::domain::ports`")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub event_id: Uuid,
        pub processed_at: DateTime<Utc>,
    }

    /// No relations.
    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// `vh_results_consumer_groups`.
pub mod consumer_group {
    use sea_orm::entity::prelude::*;
    use toolkit_db::secure::Scopable;
    use uuid::Uuid;

    /// A consumer group of this deployment at Event Broker.
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
    #[sea_orm(table_name = "vh_results_consumer_groups")]
    #[secure(unrestricted)]
    #[allow(missing_docs, reason = "described in `crate::domain::ports`")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub name: String,
        pub group_id: Uuid,
    }

    /// No relations.
    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}
