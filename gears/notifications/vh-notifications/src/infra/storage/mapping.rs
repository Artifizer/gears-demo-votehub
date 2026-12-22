//! Between rows and the models of the contract.

use sea_orm::ActiveValue::Set;
use serde::Serialize;
use serde::de::DeserializeOwned;
use uuid::Uuid;
use vh_notifications_sdk::models::{Delivery, DeliveryStatus, Message, Webhook};

use super::entity::{delivery, message, webhook};
use crate::domain::mail::{Subject, Template};
use crate::domain::ports::{DueMessage, NewMessage, Outgoing, StoreError};

/// The only channel.
const EMAIL: &str = "email";

pub const fn status_name(status: DeliveryStatus) -> &'static str {
    match status {
        DeliveryStatus::Pending => "pending",
        DeliveryStatus::Delivered => "delivered",
        DeliveryStatus::Failed => "failed",
    }
}

fn status(name: &str) -> Result<DeliveryStatus, StoreError> {
    match name {
        "pending" => Ok(DeliveryStatus::Pending),
        "delivered" => Ok(DeliveryStatus::Delivered),
        "failed" => Ok(DeliveryStatus::Failed),
        other => Err(StoreError::Failed(format!("unknown status `{other}`"))),
    }
}

pub fn to_json<T: Serialize>(value: &T) -> Result<String, StoreError> {
    serde_json::to_string(value).map_err(|err| StoreError::Failed(err.to_string()))
}

fn from_json<T: DeserializeOwned>(text: &str) -> Result<T, StoreError> {
    serde_json::from_str(text).map_err(|err| StoreError::Failed(err.to_string()))
}

fn count(value: i64) -> u32 {
    u32::try_from(value).unwrap_or_default()
}

pub fn webhook_row(webhook: &Webhook) -> Result<webhook::ActiveModel, StoreError> {
    Ok(webhook::ActiveModel {
        id: Set(webhook.id),
        owner_tenant_id: Set(webhook.owner_tenant_id),
        revision: Set(0),
        name: Set(webhook.name.clone()),
        url: Set(webhook.url.clone()),
        event_types_json: Set(to_json(&webhook.event_types)?),
        enabled: Set(webhook.enabled),
        credential_ref: Set(webhook.credential_ref.clone()),
        created_at: Set(webhook.created_at),
        last_admin_edit: Set(None),
    })
}

pub fn webhook(row: webhook::Model) -> Result<Webhook, StoreError> {
    Ok(Webhook {
        id: row.id,
        owner_tenant_id: row.owner_tenant_id,
        name: row.name,
        url: row.url,
        event_types: from_json(&row.event_types_json)?,
        enabled: row.enabled,
        credential_ref: row.credential_ref,
        created_at: row.created_at,
    })
}

pub fn delivery_row(outgoing: &Outgoing) -> Result<delivery::ActiveModel, StoreError> {
    let delivery = &outgoing.delivery;
    Ok(delivery::ActiveModel {
        id: Set(delivery.id),
        owner_tenant_id: Set(delivery.owner_tenant_id),
        revision: Set(0),
        webhook_id: Set(delivery.webhook_id),
        webhook_name: Set(delivery.webhook_name.clone()),
        event_type: Set(delivery.event_type.clone()),
        event_id: Set(delivery.event_id),
        election_id: Set(delivery.election_id),
        test: Set(delivery.test),
        body: Set(outgoing.body.clone()),
        status: Set(status_name(delivery.status).to_owned()),
        attempts: Set(delivery.attempts.into()),
        response_status: Set(delivery.response_status.map(Into::into)),
        history_json: Set(to_json(&delivery.history)?),
        last_attempt_at: Set(delivery.last_attempt_at),
        next_attempt_at: Set(delivery.next_attempt_at),
        created_at: Set(delivery.created_at),
    })
}

pub fn delivery(row: delivery::Model) -> Result<Delivery, StoreError> {
    Ok(Delivery {
        id: row.id,
        owner_tenant_id: row.owner_tenant_id,
        webhook_id: row.webhook_id,
        webhook_name: row.webhook_name,
        event_type: row.event_type,
        event_id: row.event_id,
        election_id: row.election_id,
        test: row.test,
        status: status(&row.status)?,
        attempts: count(row.attempts),
        response_status: row.response_status.and_then(|code| code.try_into().ok()),
        last_attempt_at: row.last_attempt_at,
        next_attempt_at: row.next_attempt_at,
        history: from_json(&row.history_json)?,
        created_at: row.created_at,
    })
}

pub fn message_row(
    event_id: Uuid,
    message: &NewMessage,
    now: chrono::DateTime<chrono::Utc>,
) -> message::ActiveModel {
    message::ActiveModel {
        id: Set(Uuid::new_v4()),
        owner_tenant_id: Set(message.owner_tenant_id),
        revision: Set(0),
        event_id: Set(event_id),
        recipient_id: Set(message.recipient_id),
        template: Set(message.about.template.name().to_owned()),
        election_id: Set(message.about.election_id),
        title: Set(message.about.title.clone()),
        closes_at: Set(message.about.closes_at),
        status: Set(status_name(DeliveryStatus::Pending).to_owned()),
        attempts: Set(0),
        error: Set(None),
        due_at: Set(Some(message.due_at)),
        sent_at: Set(None),
        created_at: Set(now),
    }
}

pub fn message(row: message::Model) -> Result<Message, StoreError> {
    Ok(Message {
        id: row.id,
        owner_tenant_id: row.owner_tenant_id,
        recipient_id: row.recipient_id,
        channel: EMAIL.to_owned(),
        template: row.template,
        election_id: Some(row.election_id),
        status: status(&row.status)?,
        error: row.error,
        due_at: row.due_at,
        sent_at: row.sent_at,
    })
}

pub fn due_message(row: message::Model) -> Result<DueMessage, StoreError> {
    let template = Template::parse(&row.template)
        .ok_or_else(|| StoreError::Failed(format!("unknown template `{}`", row.template)))?;
    Ok(DueMessage {
        id: row.id,
        message: NewMessage {
            owner_tenant_id: row.owner_tenant_id,
            recipient_id: row.recipient_id,
            about: Subject {
                template,
                election_id: row.election_id,
                title: row.title,
                closes_at: row.closes_at,
            },
            due_at: row.due_at.unwrap_or(row.created_at),
        },
        attempts: count(row.attempts),
        revision: row.revision,
    })
}
