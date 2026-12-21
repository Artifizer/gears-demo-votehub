use std::sync::Arc;

use toolkit_canonical_errors::CanonicalError;
use vh_onboarding_sdk::models::{NewSignup, SocialSignup};

use super::SignupService;
use crate::config::OnboardingConfig;
use crate::infra::keycloak::KeycloakSelfSignup;

fn service(allow: bool) -> SignupService {
    let config = OnboardingConfig {
        allow_self_registration: allow,
        social_providers: vec!["github".to_owned()],
    };
    SignupService::new(config, Arc::new(KeycloakSelfSignup))
}

fn valid() -> NewSignup {
    NewSignup {
        email: "ada@example.org".to_owned(),
        name: "Ada Lovelace".to_owned(),
        organization: "Analytical Society".to_owned(),
        password: "correct horse".to_owned(),
    }
}

#[test]
fn the_config_follows_the_switch() {
    assert!(service(true).signup_config().self_registration);
    assert_eq!(service(true).signup_config().social_providers, ["github"]);
    let off = service(false).signup_config();
    assert!(!off.self_registration);
    assert!(off.social_providers.is_empty());
}

#[test]
fn a_valid_signup_reaches_provisioning() {
    let result = service(true).create(&valid());
    assert!(
        matches!(result, Err(CanonicalError::Unimplemented { .. })),
        "{result:?}"
    );
}

#[test]
fn an_invalid_signup_names_every_field() {
    let signup = NewSignup {
        email: "not-an-email".to_owned(),
        name: " ".to_owned(),
        organization: String::new(),
        password: "short".to_owned(),
    };
    let result = service(true).create(&signup);
    let Err(error @ CanonicalError::InvalidArgument { .. }) = result else {
        panic!("{result:?}");
    };
    let text = format!("{error:?}");
    for field in ["email", "name", "organization", "password"] {
        assert!(text.contains(field), "{field} missing in {text}");
    }
    assert!(!text.contains("short\""), "the password leaked: {text}");
}

#[test]
fn sign_up_can_be_switched_off() {
    let result = service(false).create(&valid());
    assert!(
        matches!(result, Err(CanonicalError::FailedPrecondition { .. })),
        "{result:?}"
    );
}

#[tokio::test]
async fn a_social_signup_asks_the_idp_for_the_token() {
    let signup = SocialSignup {
        token: "broker-token".to_owned(),
        organization: "Analytical Society".to_owned(),
    };
    let result = service(true).complete_social(&signup).await;
    assert!(
        matches!(result, Err(CanonicalError::Unimplemented { .. })),
        "{result:?}"
    );
}
