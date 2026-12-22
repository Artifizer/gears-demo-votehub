//! [`GithubDirectory`] on GitHub's GraphQL API: one query lists a hundred members with
//! their names and emails, where the REST API needs a request for each person.

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::json;
use toolkit_canonical_errors::CanonicalError;
use toolkit_http::HttpClient;
use vh_onboarding_sdk::{GithubIdentity, InvitationResourceError};

use crate::domain::github::{
    GithubDirectory, GithubPeople, GithubPerson, GithubSource, best_email, refused,
};

/// Most members of one import: ten pages.
const MAX_PAGES: usize = 10;
const QUERY: &str = "\
query($organization: String!, $team: String!, $byTeam: Boolean!, $after: String) {
  organization(login: $organization) {
    team(slug: $team) @include(if: $byTeam) {
      members(first: 100, after: $after) {
        pageInfo { hasNextPage endCursor }
        nodes { ...person }
      }
    }
    membersWithRole(first: 100, after: $after) @skip(if: $byTeam) {
      pageInfo { hasNextPage endCursor }
      nodes { ...person }
    }
  }
}
fragment person on User {
  databaseId
  login
  name
  email
  organizationVerifiedDomainEmails(login: $organization)
}";

/// GitHub's GraphQL API.
pub struct GithubApi {
    url: String,
    http: HttpClient,
}

#[derive(Deserialize)]
struct Answer {
    data: Option<Data>,
    #[serde(default)]
    errors: Vec<Problem>,
}

#[derive(Deserialize)]
struct Problem {
    #[serde(rename = "type", default)]
    kind: String,
}

#[derive(Deserialize)]
struct Data {
    organization: Option<Organization>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Organization {
    team: Option<Team>,
    members_with_role: Option<Members>,
}

#[derive(Deserialize)]
struct Team {
    members: Members,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Members {
    page_info: PageInfo,
    nodes: Option<Vec<Option<User>>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageInfo {
    has_next_page: bool,
    end_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct User {
    database_id: Option<u64>,
    login: String,
    name: Option<String>,
    /// `null` when the token may not read emails.
    email: Option<String>,
    organization_verified_domain_emails: Option<Vec<String>>,
}

impl GithubApi {
    /// The API at `url`.
    ///
    /// # Errors
    /// The HTTP client cannot be built.
    pub fn new(url: String) -> anyhow::Result<Self> {
        Ok(Self {
            url,
            http: HttpClient::builder().no_redirects().build()?,
        })
    }

    async fn page(
        &self,
        source: &GithubSource,
        token: &str,
        after: Option<&str>,
    ) -> Result<Members, CanonicalError> {
        let body = json!({
            "query": QUERY,
            "variables": {
                "organization": source.organization,
                "team": source.team.as_deref().unwrap_or_default(),
                "byTeam": source.team.is_some(),
                "after": after,
            },
        });
        let response = self
            .http
            .post(&self.url)
            .bearer_auth(token)
            .json(&body)
            .map_err(|err| unavailable(&err))?
            .send()
            .await
            .map_err(|err| unavailable(&err))?;
        match response.status().as_u16() {
            200 => {}
            401 => {
                return Err(refused(
                    "token",
                    "GitHub does not accept this token: it may be mistyped or expired",
                    "INVALID_TOKEN",
                ));
            }
            403 | 429 => return Err(exhausted()),
            status => return Err(unavailable(&format!("HTTP {status}"))),
        }
        let answer: Answer = response.json().await.map_err(|err| unavailable(&err))?;
        members(answer, source)
    }
}

/// The members of one page. A field the token may not read is an error beside the data: the
/// members then come without emails.
fn members(answer: Answer, source: &GithubSource) -> Result<Members, CanonicalError> {
    let failed = |kind: &str| answer.errors.iter().any(|problem| problem.kind == kind);
    if failed("INSUFFICIENT_SCOPES") {
        return Err(refused(
            "token",
            "the token needs the scopes read:org, read:user and user:email",
            "INSUFFICIENT_SCOPES",
        ));
    }
    if failed("RATE_LIMITED") || failed("RATE_LIMIT") {
        return Err(exhausted());
    }
    let forbidden = failed("FORBIDDEN");
    let Some(data) = answer.data else {
        return Err(unavailable(&"no data"));
    };
    let Some(organization) = data.organization else {
        return Err(if forbidden {
            refused(
                "token",
                "the organization does not let this token in: authorize it for single sign-on, or use another",
                "FORBIDDEN",
            )
        } else {
            refused(
                "organization",
                "GitHub has no such organization, or the token may not see it",
                "NOT_FOUND",
            )
        });
    };
    let found = if source.team.is_some() {
        organization.team.map(|team| team.members)
    } else {
        organization.members_with_role
    };
    found.ok_or_else(|| {
        if source.team.is_some() {
            refused(
                "team",
                "the organization has no such team, or the token may not see it",
                "NOT_FOUND",
            )
        } else {
            refused(
                "token",
                "the token may not list the members of this organization",
                "FORBIDDEN",
            )
        }
    })
}

#[async_trait]
impl GithubDirectory for GithubApi {
    async fn members(
        &self,
        source: &GithubSource,
        token: &str,
    ) -> Result<GithubPeople, CanonicalError> {
        let mut found = GithubPeople::default();
        let mut after = None;
        for _ in 0..MAX_PAGES {
            let page = self.page(source, token, after.as_deref()).await?;
            let users = page.nodes.unwrap_or_default().into_iter().flatten();
            found.people.extend(users.filter_map(person));
            after = page.page_info.end_cursor;
            found.truncated = page.page_info.has_next_page;
            if !found.truncated || after.is_none() {
                break;
            }
        }
        Ok(found)
    }
}

fn person(user: User) -> Option<GithubPerson> {
    let verified = user.organization_verified_domain_emails.unwrap_or_default();
    let (email, email_verified) =
        best_email(&verified, user.email.as_deref().unwrap_or_default()).unzip();
    Some(GithubPerson {
        identity: GithubIdentity {
            id: user.database_id?,
            login: user.login,
            email,
        },
        email_verified: email_verified.unwrap_or(false),
        name: user.name,
    })
}

fn exhausted() -> CanonicalError {
    InvitationResourceError::resource_exhausted(
        "GitHub takes no more requests with this token for now, try again later",
    )
    .with_quota_violation("github", "requests to GitHub")
    .create()
}

/// Neither the log nor the answer carries the token.
fn unavailable(err: &dyn std::fmt::Display) -> CanonicalError {
    tracing::warn!(error = %err, "github call failed");
    CanonicalError::service_unavailable().create()
}

#[cfg(test)]
#[path = "github_tests.rs"]
mod github_tests;
