//! `SeaORM` entities of Election Manager.

/// `vh_elections_elections`.
pub mod election {
    use chrono::{DateTime, Utc};
    use sea_orm::entity::prelude::*;
    use toolkit_db::secure::Scopable;
    use uuid::Uuid;

    /// An election without its parts; enumerations hold their JSON names.
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
    #[sea_orm(table_name = "vh_elections_elections")]
    #[secure(
        tenant_col = "owner_tenant_id",
        resource_col = "id",
        no_owner,
        no_type,
        pep_prop(collection_id = "collection_group_id")
    )]
    #[allow(
        missing_docs,
        reason = "the fields of `vh_elections_sdk::models::Election`"
    )]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: Uuid,
        pub owner_tenant_id: Uuid,
        pub collection_group_id: Option<Uuid>,
        pub title: String,
        #[sea_orm(column_type = "Text")]
        pub description: String,
        pub kind: String,
        pub status: String,
        pub secrecy: String,
        pub opens_at: DateTime<Utc>,
        pub closes_at: DateTime<Utc>,
        pub quorum_kind: String,
        pub quorum_value: Option<i64>,
        pub results_visibility: String,
        pub voter_limit: Option<i64>,
        pub eligible_count: Option<i64>,
        pub unit_held: bool,
        pub revision: i64,
        pub created_at: DateTime<Utc>,
        pub updated_at: DateTime<Utc>,
        pub released_at: Option<DateTime<Utc>>,
        pub released_by: Option<Uuid>,
        pub last_admin_edit: Option<Uuid>,
    }

    /// No relations: the store joins by hand, within one tenant.
    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// `vh_elections_questions`.
pub mod question {
    use sea_orm::entity::prelude::*;
    use toolkit_db::secure::Scopable;
    use uuid::Uuid;

    /// A question; `method_config` is JSON text.
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
    #[sea_orm(table_name = "vh_elections_questions")]
    #[secure(tenant_col = "owner_tenant_id", resource_col = "id", no_owner, no_type)]
    #[allow(
        missing_docs,
        reason = "the fields of `vh_elections_sdk::models::Question`"
    )]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: Uuid,
        pub owner_tenant_id: Uuid,
        pub election_id: Uuid,
        pub position: i32,
        pub title: String,
        #[sea_orm(column_type = "Text")]
        pub description: String,
        pub method_type: String,
        #[sea_orm(column_type = "Text")]
        pub method_config: String,
        pub required: bool,
    }

    /// No relations.
    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// `vh_elections_options`.
pub mod option {
    use sea_orm::entity::prelude::*;
    use toolkit_db::secure::Scopable;
    use uuid::Uuid;

    /// An option of a question.
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
    #[sea_orm(table_name = "vh_elections_options")]
    #[secure(tenant_col = "owner_tenant_id", resource_col = "id", no_owner, no_type)]
    #[allow(
        missing_docs,
        reason = "the fields of `vh_elections_sdk::models::ElectionOption`"
    )]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: Uuid,
        pub owner_tenant_id: Uuid,
        pub election_id: Uuid,
        pub question_id: Uuid,
        pub position: i32,
        pub label: String,
    }

    /// No relations.
    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// `vh_elections_eligible_groups`.
pub mod eligible_group {
    use sea_orm::entity::prelude::*;
    use toolkit_db::secure::Scopable;
    use uuid::Uuid;

    /// A group whose members may vote.
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
    #[sea_orm(table_name = "vh_elections_eligible_groups")]
    #[secure(
        tenant_col = "owner_tenant_id",
        resource_col = "election_id",
        no_owner,
        no_type
    )]
    #[allow(
        missing_docs,
        reason = "the fields of `vh_elections_sdk::models::EligibleGroup`"
    )]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub election_id: Uuid,
        #[sea_orm(primary_key, auto_increment = false)]
        pub group_id: Uuid,
        pub owner_tenant_id: Uuid,
        pub include_subgroups: bool,
    }

    /// No relations.
    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// `vh_elections_eligibility_snapshot`.
pub mod voter {
    use sea_orm::entity::prelude::*;
    use toolkit_db::secure::Scopable;
    use uuid::Uuid;

    /// A user who may vote in an election.
    #[allow(
        clippy::struct_field_names,
        reason = "the fields are the columns: three ids"
    )]
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
    #[sea_orm(table_name = "vh_elections_eligibility_snapshot")]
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
        /// User id.
        #[sea_orm(primary_key, auto_increment = false)]
        pub user_id: Uuid,
        /// Tenant of the election.
        pub owner_tenant_id: Uuid,
    }

    /// No relations: users live in Account Management.
    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}
