//! `SeaORM` entities of `vh_licensing_usage` and `vh_licensing_active_elections`.

/// Units of a limit an account uses.
pub mod usage {
    use sea_orm::entity::prelude::*;
    use toolkit_db::secure::Scopable;
    use uuid::Uuid;

    /// The counter of one account.
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
    #[sea_orm(table_name = "vh_licensing_usage")]
    #[secure(
        tenant_col = "owner_tenant_id",
        resource_col = "owner_tenant_id",
        no_owner,
        no_type
    )]
    pub struct Model {
        /// The account's tenant.
        #[sea_orm(primary_key, auto_increment = false)]
        pub owner_tenant_id: Uuid,
        /// Elections scheduled or open.
        pub active_elections: i64,
    }

    /// No relations.
    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// Which elections hold the units.
pub mod active_election {
    use chrono::{DateTime, Utc};
    use sea_orm::entity::prelude::*;
    use toolkit_db::secure::Scopable;
    use uuid::Uuid;

    /// The unit of one election.
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
    #[sea_orm(table_name = "vh_licensing_active_elections")]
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
        /// The account the unit was taken from.
        pub owner_tenant_id: Uuid,
        /// When.
        pub allocated_at: DateTime<Utc>,
    }

    /// No relations: elections live in Election Manager.
    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}
