//! What a webhook must look like.

use std::net::IpAddr;

use toolkit_canonical_errors::CanonicalError;
use url::{Host, Url};
use vh_elections_sdk::gts::events;
use vh_notifications_sdk::WebhookResourceError;
use vh_notifications_sdk::models::Webhook;

use super::address::is_public;

/// The event types a webhook can ask for (VH-INT-001).
pub const EVENT_TYPES: [&str; 3] = [events::OPENED, events::CLOSED, events::RELEASED];

const NAME_MAX: usize = 100;
const URL_MAX: usize = 2000;
const SECRET_MIN: usize = 16;
const SECRET_MAX: usize = 256;

fn invalid(field: &str, description: &str, reason: &str) -> CanonicalError {
    WebhookResourceError::invalid_argument()
        .with_field_violation(field, description, reason)
        .create()
}

/// Checks a webhook before it is stored; `trusted` origins may be plain HTTP and internal.
///
/// # Errors
/// `InvalidArgument` names the first wrong field.
pub fn check(webhook: &Webhook, trusted: &[String]) -> Result<(), CanonicalError> {
    let name = webhook.name.trim();
    if name.is_empty() || name.chars().count() > NAME_MAX {
        return Err(invalid("name", "1 to 100 characters", "INVALID_LENGTH"));
    }
    check_url(&webhook.url, trusted)?;
    let mut seen = Vec::new();
    for event_type in &webhook.event_types {
        if !EVENT_TYPES.contains(&event_type.as_str()) {
            return Err(invalid(
                "event_types",
                "webhooks deliver the opened, closed and released events of elections",
                "UNKNOWN_EVENT_TYPE",
            ));
        }
        if seen.contains(&event_type) {
            return Err(invalid("event_types", "listed twice", "DUPLICATE"));
        }
        seen.push(event_type);
    }
    if seen.is_empty() {
        return Err(invalid("event_types", "at least one", "REQUIRED"));
    }
    Ok(())
}

fn check_url(text: &str, trusted: &[String]) -> Result<(), CanonicalError> {
    let refused = |description: &str, reason| Err(invalid("url", description, reason));
    let Ok(url) = Url::parse(text) else {
        return refused("not a URL", "INVALID_URL");
    };
    if text.len() > URL_MAX {
        return refused("too long", "INVALID_LENGTH");
    }
    if !url.username().is_empty() || url.password().is_some() || url.fragment().is_some() {
        return refused(
            "without a user name, a password or a fragment",
            "INVALID_URL",
        );
    }
    if is_trusted(&url, trusted) {
        return Ok(());
    }
    if url.scheme() != "https" {
        return refused("use an https:// URL", "HTTPS_REQUIRED");
    }
    // Names are looked up, and checked, at each delivery.
    let literal: Option<IpAddr> = match url.host() {
        Some(Host::Ipv4(address)) => Some(address.into()),
        Some(Host::Ipv6(address)) => Some(address.into()),
        _ => None,
    };
    if literal.is_some_and(|address| !is_public(address)) {
        return refused("not an address of the public internet", "INTERNAL_ADDRESS");
    }
    Ok(())
}

/// Whether the operator allows the origin of `url` as it is.
#[must_use]
pub fn is_trusted(url: &Url, trusted: &[String]) -> bool {
    trusted.contains(&url.origin().ascii_serialization())
}

/// Checks a signing secret. It is never repeated in the error.
///
/// # Errors
/// `InvalidArgument`.
pub fn check_secret(secret: &str) -> Result<(), CanonicalError> {
    if (SECRET_MIN..=SECRET_MAX).contains(&secret.len()) {
        return Ok(());
    }
    Err(invalid("secret", "16 to 256 characters", "INVALID_LENGTH"))
}

#[cfg(test)]
#[path = "rules_tests.rs"]
mod rules_tests;
