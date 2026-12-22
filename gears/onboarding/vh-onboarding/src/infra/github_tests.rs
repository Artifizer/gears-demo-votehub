//! The GitHub client against a stub of its GraphQL API.

use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::post;
use axum::{Json, Router};
use serde_json::{Value, json};
use toolkit_canonical_errors::CanonicalError;

use super::GithubApi;
use crate::domain::github::{GithubDirectory, GithubSource};

fn user(id: u64, login: &str, email: &str, verified: &[&str]) -> Value {
    json!({
        "databaseId": id, "login": login, "name": null, "email": email,
        "organizationVerifiedDomainEmails": verified,
    })
}

async fn graphql(headers: HeaderMap, Json(body): Json<Value>) -> impl IntoResponse {
    let given = &body["variables"];
    let problem = |kind: &str| json!({"data": {"organization": null}, "errors": [{"type": kind}]});
    let answer = match headers["authorization"].to_str().unwrap() {
        "Bearer good" => {
            let last = given["after"] == "next";
            let nodes = if last {
                json!([user(3, "cleo", "3+cleo@users.noreply.github.com", &[])])
            } else {
                json!([
                    user(1, "ada", "ada@home.example", &["Ada@Acme.example"]),
                    null,
                    user(2, "bob", "bob@home.example", &[]),
                ])
            };
            let page = json!({
                "pageInfo": {"hasNextPage": !last, "endCursor": "next"}, "nodes": nodes,
            });
            match (
                given["organization"].as_str().unwrap(),
                given["byTeam"].as_bool().unwrap(),
            ) {
                ("acme", false) => json!({"data": {"organization": {"membersWithRole": page}}}),
                ("acme", true) if given["team"] == "core" => {
                    json!({"data": {"organization": {"team": {"members": page}}}})
                }
                ("acme", true) => json!({"data": {"organization": {"team": null}}}),
                _ => problem("NOT_FOUND"),
            }
        }
        "Bearer narrow" => json!({"errors": [{"type": "INSUFFICIENT_SCOPES"}]}),
        "Bearer sso" => problem("FORBIDDEN"),
        "Bearer busy" => return StatusCode::TOO_MANY_REQUESTS.into_response(),
        "Bearer down" => return StatusCode::BAD_GATEWAY.into_response(),
        _ => return StatusCode::UNAUTHORIZED.into_response(),
    };
    Json(answer).into_response()
}

async fn api() -> GithubApi {
    let router = Router::new().route("/graphql", post(graphql));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await });
    GithubApi::new(format!("http://{address}/graphql")).unwrap()
}

fn source(organization: &str, team: Option<&str>) -> GithubSource {
    GithubSource {
        organization: organization.to_owned(),
        team: team.map(str::to_owned),
    }
}

#[tokio::test]
async fn every_page_of_an_organization_or_a_team_is_read() {
    let api = api().await;
    for team in [None, Some("core")] {
        let found = api.members(&source("acme", team), "good").await.unwrap();
        assert!(!found.truncated);
        let people: Vec<_> = found
            .people
            .iter()
            .map(|p| {
                (
                    p.identity.login.as_str(),
                    p.identity.email.as_deref(),
                    p.email_verified,
                )
            })
            .collect();
        assert_eq!(
            people,
            [
                ("ada", Some("ada@acme.example"), true),
                ("bob", Some("bob@home.example"), false),
                ("cleo", None, false),
            ]
        );
    }
}

#[tokio::test]
async fn a_refusal_names_what_to_change() {
    let api = api().await;
    for (organization, team, token, field) in [
        ("nobody", None, "good", "\"organization\""),
        ("acme", Some("none"), "good", "\"team\""),
        ("acme", None, "wrong", "\"token\""),
        ("acme", None, "narrow", "\"token\""),
        ("acme", None, "sso", "\"token\""),
    ] {
        let err = api.members(&source(organization, team), token).await;
        let err = err.unwrap_err();
        assert!(
            matches!(err, CanonicalError::InvalidArgument { .. }),
            "{err:?}"
        );
        assert!(format!("{err:?}").contains(field), "{token}: {err:?}");
    }
    let busy = api.members(&source("acme", None), "busy").await;
    assert!(matches!(
        busy,
        Err(CanonicalError::ResourceExhausted { .. })
    ));
    let down = api.members(&source("acme", None), "down").await;
    assert!(matches!(
        down,
        Err(CanonicalError::ServiceUnavailable { .. })
    ));
}
