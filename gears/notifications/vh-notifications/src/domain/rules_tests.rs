use toolkit_canonical_errors::CanonicalError;
use vh_elections_sdk::gts::events;
use vh_notifications_sdk::models::Webhook;

use super::{check, check_secret};
use crate::domain::test_support::webhook;

const RECEIVER: &str = "http://receiver:8074";

fn with_url(url: &str) -> Webhook {
    Webhook {
        url: url.to_owned(),
        ..webhook()
    }
}

fn is_refused(result: &Result<(), CanonicalError>) -> bool {
    matches!(result, Err(CanonicalError::InvalidArgument { .. }))
}

#[test]
fn an_endpoint_is_public_https_or_trusted_by_the_operator() {
    let trusted = [RECEIVER.to_owned()];
    for url in [
        "https://hooks.example.com/votes?x=1",
        "https://hooks.example.com:8443/",
        "https://8.8.8.8/",
        "http://receiver:8074/results",
    ] {
        assert!(check(&with_url(url), &trusted).is_ok(), "{url}");
    }
    for url in [
        "",
        "not a url",
        "http://hooks.example.com/",
        "ftp://hooks.example.com/",
        "https://user:pass@hooks.example.com/",
        "https://hooks.example.com/#top",
        "https://127.0.0.1/",
        "https://[::1]/",
        "https://0x7f.1/",
        "https://169.254.169.254/latest/meta-data",
        "http://receiver:8075/",
        "http://receiver:8074@evil.example/",
    ] {
        assert!(is_refused(&check(&with_url(url), &trusted)), "{url}");
    }
    assert!(is_refused(&check(&with_url("http://receiver:8074/"), &[])));
}

#[test]
fn names_event_types_and_secrets_are_checked() {
    let types = |types: &[&str]| Webhook {
        event_types: types.iter().map(|t| (*t).to_owned()).collect(),
        ..webhook()
    };
    assert!(check(&types(&[events::OPENED, events::RELEASED]), &[]).is_ok());
    for wrong in [
        types(&[]),
        types(&[events::INVITED]),
        types(&[events::OPENED, events::OPENED]),
        Webhook {
            name: "  ".to_owned(),
            ..webhook()
        },
    ] {
        assert!(is_refused(&check(&wrong, &[])), "{wrong:?}");
    }
    assert!(check_secret("sixteen-letters!").is_ok());
    let err = check_secret("short").unwrap_err();
    assert!(!format!("{err:?}").contains("short"));
}
