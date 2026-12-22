//! `SeaORM` entities of Notification Manager.

/// `vh_notifications_webhooks`.
pub mod webhook {
    use chrono::{DateTime, Utc};
    use sea_orm::entity::prelude::*;
    use toolkit_db::secure::Scopable;
    use uuid::Uuid;

    /// A webhook; the event types are JSON.
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
    #[sea_orm(table_name = "vh_notifications_webhooks")]
    #[secure(tenant_col = "owner_tenant_id", resource_col = "id", no_owner, no_type)]
    #[allow(
        missing_docs,
        reason = "described in the contract and `crate::domain::ports`"
    )]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: Uuid,
        pub owner_tenant_id: Uuid,
        pub revision: i64,
        pub name: String,
        #[sea_orm(column_type = "Text")]
        pub url: String,
        #[sea_orm(column_type = "Text")]
        pub event_types_json: String,
        pub enabled: bool,
        pub credential_ref: Option<String>,
        pub created_at: DateTime<Utc>,
        pub last_admin_edit: Option<Uuid>,
    }

    /// No relations.
    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// `vh_notifications_deliveries`.
pub mod delivery {
    use chrono::{DateTime, Utc};
    use sea_orm::entity::prelude::*;
    use toolkit_db::secure::Scopable;
    use uuid::Uuid;

    /// A delivery; the attempts are JSON.
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
    #[sea_orm(table_name = "vh_notifications_deliveries")]
    #[secure(tenant_col = "owner_tenant_id", resource_col = "id", no_owner, no_type)]
    #[allow(
        missing_docs,
        reason = "described in the contract and `crate::domain::ports`"
    )]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: Uuid,
        pub owner_tenant_id: Uuid,
        pub revision: i64,
        pub webhook_id: Uuid,
        pub webhook_name: String,
        pub event_type: String,
        pub event_id: Uuid,
        pub election_id: Option<Uuid>,
        pub test: bool,
        #[sea_orm(column_type = "Text")]
        pub body: String,
        pub status: String,
        pub attempts: i64,
        pub response_status: Option<i32>,
        #[sea_orm(column_type = "Text")]
        pub history_json: String,
        pub last_attempt_at: Option<DateTime<Utc>>,
        pub next_attempt_at: Option<DateTime<Utc>>,
        pub created_at: DateTime<Utc>,
    }

    /// No relations.
    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// `vh_notifications_messages`.
pub mod message {
    use chrono::{DateTime, Utc};
    use sea_orm::entity::prelude::*;
    use toolkit_db::secure::Scopable;
    use uuid::Uuid;

    /// A mail to a user.
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
    #[sea_orm(table_name = "vh_notifications_messages")]
    #[secure(
        tenant_col = "owner_tenant_id",
        resource_col = "id",
        owner_col = "recipient_id",
        no_type
    )]
    #[allow(
        missing_docs,
        reason = "described in the contract and `crate::domain::ports`"
    )]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: Uuid,
        pub owner_tenant_id: Uuid,
        pub revision: i64,
        pub event_id: Uuid,
        pub recipient_id: Uuid,
        pub template: String,
        pub election_id: Uuid,
        #[sea_orm(column_type = "Text")]
        pub title: String,
        pub closes_at: DateTime<Utc>,
        pub status: String,
        pub attempts: i64,
        #[sea_orm(column_type = "Text", nullable)]
        pub error: Option<String>,
        pub due_at: Option<DateTime<Utc>>,
        pub sent_at: Option<DateTime<Utc>>,
        pub created_at: DateTime<Utc>,
    }

    /// No relations.
    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// `vh_notifications_processed_events`.
pub mod processed_event {
    use chrono::{DateTime, Utc};
    use sea_orm::entity::prelude::*;
    use toolkit_db::secure::Scopable;
    use uuid::Uuid;

    /// A handled event. It says nothing about a tenant, so it has no owner.
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
    #[sea_orm(table_name = "vh_notifications_processed_events")]
    #[secure(unrestricted)]
    #[allow(
        missing_docs,
        reason = "described in the contract and `crate::domain::ports`"
    )]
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

/// `vh_notifications_consumer_groups`.
pub mod consumer_group {
    use sea_orm::entity::prelude::*;
    use toolkit_db::secure::Scopable;
    use uuid::Uuid;

    /// A consumer group of this deployment at Event Broker.
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
    #[sea_orm(table_name = "vh_notifications_consumer_groups")]
    #[secure(unrestricted)]
    #[allow(
        missing_docs,
        reason = "described in the contract and `crate::domain::ports`"
    )]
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
