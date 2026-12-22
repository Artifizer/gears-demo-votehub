//! The Keycloak client against a stub of the endpoints it calls.

use std::sync::{Arc, Mutex};

use axum::extract::{Path, RawQuery, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde_json::{Value, json};
use toolkit_canonical_errors::CanonicalError;
use uuid::Uuid;
use vh_onboarding_sdk::{GithubIdentity, SelfSignupIdpV1};

use super::{KeycloakSelfSignup, encode};
use crate::config::KeycloakConfig;

const USER: Uuid = Uuid::from_u128(7);
const ORGANIZATION: Uuid = Uuid::from_u128(8);
const GROUP: Uuid = Uuid::from_u128(9);
type Seen = Arc<Mutex<Vec<Value>>>;

async fn keycloak() -> (KeycloakSelfSignup, Seen) {
    let seen = Seen::default();
    let router = Router::new()
        .route(
            "/realms/votehub/protocol/openid-connect/token",
            post(|| async { Json(json!({"access_token": "admin"})) }),
        )
        .route(
            "/realms/votehub/protocol/openid-connect/userinfo",
            get(|headers: HeaderMap| async move {
                if headers["authorization"] == "Bearer good" {
                    Ok(Json(json!({"sub": USER})))
                } else {
                    Err(StatusCode::UNAUTHORIZED)
                }
            }),
        )
        .route(
            "/admin/realms/votehub/users/{id}",
            get(|| async {
                Json(json!({
                    "email": "ada@example.org", "emailVerified": true,
                    "attributes": {"locale": ["en"], "tenant_id": [ORGANIZATION]},
                    "requiredActions": ["VERIFY_EMAIL"],
                }))
            })
            .put(
                |State(seen): State<Seen>, Json(body): Json<Value>| async move {
                    seen.lock().unwrap().push(body);
                    StatusCode::NO_CONTENT
                },
            ),
        )
        .route(
            "/admin/realms/votehub/users",
            get(|RawQuery(query): RawQuery| async move {
                let query = query.unwrap();
                let known = query.starts_with("idpAlias=github&idpUserId=1&")
                    || query.starts_with("email=grace%2Bvote%40example.org&exact=true&");
                Json(if known {
                    json!([{"email": "x@example.org", "attributes": {"tenant_id": [ORGANIZATION]}}])
                } else {
                    json!([])
                })
            }),
        )
        .route(
            "/admin/realms/votehub/users/{id}/federated-identity/github",
            post(
                |State(seen): State<Seen>, Json(body): Json<Value>| async move {
                    seen.lock().unwrap().push(body);
                    StatusCode::NO_CONTENT
                },
            ),
        )
        .route(
            "/admin/realms/votehub/users/{id}/execute-actions-email",
            put(
                |State(seen): State<Seen>,
                 Path(id): Path<Uuid>,
                 RawQuery(query): RawQuery,
                 Json(actions): Json<Value>| async move {
                    seen.lock()
                        .unwrap()
                        .push(json!({"id": id, "query": query, "actions": actions}));
                    StatusCode::NO_CONTENT
                },
            ),
        )
        .route(
            "/admin/realms/votehub/group-by-path/{*path}",
            get(
                |State(seen): State<Seen>, Path(path): Path<String>| async move {
                    seen.lock().unwrap().push(json!({"path": path}));
                    Json(json!({"id": GROUP, "name": "ignored"}))
                },
            ),
        )
        .route(
            "/admin/realms/votehub/users/{id}/groups/{group}",
            put(
                |State(seen): State<Seen>, Path((id, group)): Path<(Uuid, Uuid)>| async move {
                    seen.lock()
                        .unwrap()
                        .push(json!({"user": id, "group": group}));
                    StatusCode::NO_CONTENT
                },
            ),
        )
        .with_state(Arc::clone(&seen));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await });
    let client = KeycloakSelfSignup::new(KeycloakConfig {
        base_url: format!("http://{address}/"),
        realm: "votehub".to_owned(),
        client_id: "votehub-onboarding".to_owned(),
        client_secret: "s3cr3t".to_owned(),
        web_client_id: "votehub-web".to_owned(),
        web_url: "http://localhost:8078/".to_owned(),
        tenant_group_root: "/tenants".to_owned(),
    })
    .unwrap();
    (client, seen)
}

#[tokio::test]
async fn a_token_is_traced_to_its_user() {
    let (client, _) = keycloak().await;
    let identity = client.identify("good").await.unwrap();
    assert_eq!(
        (identity.user_id, identity.tenant_id),
        (USER, Some(ORGANIZATION))
    );
    assert!(identity.email_verified);
    let forged = client.identify("bad").await;
    assert!(
        matches!(forged, Err(CanonicalError::Unauthenticated { .. })),
        "{forged:?}"
    );
}

fn github(id: u64, email: Option<&str>) -> GithubIdentity {
    GithubIdentity {
        id,
        login: "ada".to_owned(),
        email: email.map(str::to_owned),
    }
}

#[tokio::test]
async fn people_are_found_by_their_github_account_or_email() {
    let (client, _) = keycloak().await;
    let people = [
        github(5, None),
        github(1, None),
        github(6, Some("grace+vote@example.org")),
        github(7, Some("nobody@example.org")),
    ];
    let tenants = client.tenants_of(&people).await.unwrap();
    assert_eq!(
        tenants,
        [None, Some(ORGANIZATION), Some(ORGANIZATION), None]
    );
}

#[tokio::test]
async fn a_github_account_is_linked_by_its_number() {
    let (client, seen) = keycloak().await;
    client.link_github(USER, &github(42, None)).await.unwrap();
    assert_eq!(
        *seen.lock().unwrap(),
        [json!({"identityProvider": "github", "userId": "42", "userName": "ada"})]
    );
}

#[tokio::test]
async fn emails_lead_back_to_the_web_app() {
    let (client, seen) = keycloak().await;
    client.send_password_setup_email(USER).await.unwrap();
    let call = seen.lock().unwrap().remove(0);
    assert_eq!(call["actions"], json!(["UPDATE_PASSWORD", "VERIFY_EMAIL"]));
    assert_eq!(
        call["query"],
        "client_id=votehub-web&redirect_uri=http%3A%2F%2Flocalhost%3A8078%2F"
    );
}

#[tokio::test]
async fn marking_verified_keeps_the_other_attributes() {
    let (client, seen) = keycloak().await;
    client.mark_verified(USER).await.unwrap();
    let body = seen.lock().unwrap().remove(0);
    assert_eq!(
        body["attributes"],
        json!({"locale": ["en"], "tenant_id": [ORGANIZATION]})
    );
    assert_eq!(body["requiredActions"], json!([]));
}

#[tokio::test]
async fn joining_adds_the_user_to_the_group_of_the_tenant() {
    let (client, seen) = keycloak().await;
    client.join_organization(USER, ORGANIZATION).await.unwrap();
    assert_eq!(
        *seen.lock().unwrap(),
        [
            json!({"path": format!("tenants/{ORGANIZATION}")}),
            json!({"user": USER, "group": GROUP})
        ]
    );
}

#[tokio::test]
async fn leaving_clears_only_the_binding_to_that_organization() {
    let (client, seen) = keycloak().await;
    client.leave_organization(USER, GROUP).await.unwrap();
    assert!(seen.lock().unwrap().is_empty(), "another organization");
    client.leave_organization(USER, ORGANIZATION).await.unwrap();
    let body = seen.lock().unwrap().remove(0);
    assert_eq!(body["attributes"], json!({"locale": ["en"]}));
    assert_eq!(body["email"], "ada@example.org");
}

#[test]
fn the_secret_is_not_printed() {
    let config = KeycloakConfig {
        base_url: String::new(),
        realm: String::new(),
        client_id: String::new(),
        client_secret: "s3cr3t".to_owned(),
        web_client_id: String::new(),
        web_url: String::new(),
        tenant_group_root: String::new(),
    };
    assert!(!format!("{config:?}").contains("s3cr3t"));
    assert_eq!(encode("a b&c"), "a%20b%26c");
}
