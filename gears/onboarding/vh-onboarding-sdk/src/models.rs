//! Models of the Onboarding contracts (DESIGN §6.5).
//!
//! Field names are the JSON names. Secrets (`password`, `token`) are write-only.

use std::fmt;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use vh_access_sdk::models::Role;

/// An email and password sign-up. `Debug` hides the password.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewSignup {
    /// Email; Keycloak verifies it before the first token.
    pub email: String,
    /// Full name.
    pub name: String,
    /// Name of the new organization (AM tenant).
    pub organization: String,
    /// Password (write-only), handed to the identity provider.
    pub password: String,
}

impl fmt::Debug for NewSignup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NewSignup")
            .field("email", &self.email)
            .field("name", &self.name)
            .field("organization", &self.organization)
            .field("password", &"<redacted>")
            .finish()
    }
}

/// Completion of a first social sign-in: the user signed in through GitHub or Google and
/// belongs to no organization yet. `Debug` hides the token.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct SocialSignup {
    /// The access token of that sign-in; Keycloak confirms whose it is.
    pub token: String,
    /// Name of the new organization (AM tenant).
    pub organization: String,
}

impl fmt::Debug for SocialSignup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SocialSignup")
            .field("token", &"<redacted>")
            .field("organization", &self.organization)
            .finish()
    }
}

/// State of a sign-up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SignupStatus {
    /// Created; the user must confirm the email before signing in.
    PendingVerification,
    /// Created and usable (social sign-up: the email was already verified).
    Active,
}

/// A sign-up that was accepted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct SignupAccepted {
    /// Sign-up id (steps are idempotent by it).
    pub signup_id: Uuid,
    /// State.
    pub status: SignupStatus,
}

/// What the sign-up page needs to know.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct SignupConfig {
    /// Whether self-registration is on in this deployment.
    pub self_registration: bool,
    /// Social providers enabled in Keycloak (`github`, `google`), for sign-in also where
    /// self-registration is off.
    pub social_providers: Vec<String>,
}

/// The user behind an access token, as the identity provider reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedInIdentity {
    /// User id at the identity provider.
    pub user_id: Uuid,
    /// Email.
    pub email: String,
    /// Whether the address is confirmed.
    pub email_verified: bool,
    /// The organization or faculty the user already belongs to.
    pub tenant_id: Option<Uuid>,
}

/// An invitation of a new user to the caller's organization.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewInvitation {
    /// Tenant (organization or faculty) the user belongs to.
    pub tenant_id: Uuid,
    /// Email; the set-password link goes there.
    pub email: String,
    /// Given name.
    pub first_name: String,
    /// Family name.
    pub last_name: String,
    /// Roles to assign at `tenant_id`.
    #[serde(default)]
    pub roles: Vec<Role>,
}

/// A user who was invited.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Invitation {
    /// The new user.
    pub user_id: Uuid,
    /// Tenant the user belongs to.
    pub tenant_id: Uuid,
    /// Email the link was sent to.
    pub email: String,
}

/// Asks for the members of a GitHub organization or team. `Debug` hides the token.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewGithubImport {
    /// Tenant (organization or faculty) to invite them to.
    pub tenant_id: Uuid,
    /// GitHub organization, as in its address.
    pub organization: String,
    /// Team of the organization, as in its address; the whole organization when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<String>,
    /// Token of a GitHub user who may see the members (write-only). It is used for this
    /// request and not kept.
    pub token: String,
}

impl fmt::Debug for NewGithubImport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NewGithubImport")
            .field("tenant_id", &self.tenant_id)
            .field("organization", &self.organization)
            .field("team", &self.team)
            .field("token", &"<redacted>")
            .finish()
    }
}

/// Whether a GitHub member can be invited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum GithubMemberStatus {
    /// Not among the users the caller administers.
    Uninvited,
    /// Already a user the caller administers.
    Member,
}

/// A member of a GitHub organization or team.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct GithubMember {
    /// GitHub username.
    pub login: String,
    /// Given name; the username when the profile has no name.
    pub first_name: String,
    /// Family name; the username when the profile has no name.
    pub last_name: String,
    /// Email GitHub shows for them; most people hide it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// Whether they can be invited.
    pub status: GithubMemberStatus,
}

/// The members GitHub listed. Onboarding remembers them for half an hour, for the
/// invitations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct GithubImport {
    /// Id, for the invitations.
    pub id: Uuid,
    /// Tenant they are invited to.
    pub tenant_id: Uuid,
    /// Members, by username.
    pub members: Vec<GithubMember>,
    /// Whether there are more members than an import takes.
    pub truncated: bool,
}

/// A member to invite, with the details the administrator confirmed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct GithubInvitee {
    /// GitHub username, one of the import's.
    pub login: String,
    /// Email the invitation goes to.
    pub email: String,
    /// Given name.
    pub first_name: String,
    /// Family name.
    pub last_name: String,
}

/// Invitations of members of an import.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewGithubInvitations {
    /// Whom to invite, at most 50 at a time.
    pub people: Vec<GithubInvitee>,
    /// Roles each of them gets.
    #[serde(default)]
    pub roles: Vec<Role>,
}

/// How an invitation went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum GithubInvitationStatus {
    /// Invited; the email is on its way.
    Invited,
    /// A user with this email exists.
    AlreadyRegistered,
    /// Not invited: the name or the email was refused, or a service did not answer.
    Failed,
}

/// The outcome for one person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct GithubInvitationResult {
    /// GitHub username.
    pub login: String,
    /// Outcome.
    pub status: GithubInvitationStatus,
    /// Whether their GitHub account already opens the new user.
    pub github_linked: bool,
}

/// The outcomes, in the order of the request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct GithubInvitations {
    /// One per person.
    pub results: Vec<GithubInvitationResult>,
}

// `OperationBuilder` accepts only DTOs marked as API DTOs; the derives above do the
// work, these are tag traits.
mod api_dto_markers {
    use toolkit::api::api_dto::{RequestApiDto, ResponseApiDto};

    use super::{
        GithubImport, GithubInvitations, Invitation, NewGithubImport, NewGithubInvitations,
        NewInvitation, NewSignup, SignupAccepted, SignupConfig, SocialSignup,
    };

    impl RequestApiDto for NewGithubImport {}
    impl ResponseApiDto for GithubImport {}
    impl RequestApiDto for NewGithubInvitations {}
    impl ResponseApiDto for GithubInvitations {}
    impl RequestApiDto for NewInvitation {}
    impl ResponseApiDto for Invitation {}
    impl RequestApiDto for NewSignup {}
    impl RequestApiDto for SocialSignup {}
    impl ResponseApiDto for SignupAccepted {}
    impl ResponseApiDto for SignupConfig {}
}

#[cfg(test)]
mod tests {
    use super::{NewGithubImport, NewSignup, SocialSignup};

    #[test]
    fn debug_hides_the_secrets() {
        let signup = NewSignup {
            password: "s3cr3t-pass".to_owned(),
            ..NewSignup::default()
        };
        let social = SocialSignup {
            token: "s3cr3t-token".to_owned(),
            ..SocialSignup::default()
        };
        let import = NewGithubImport {
            token: "s3cr3t-github".to_owned(),
            ..NewGithubImport::default()
        };
        let printed = format!("{signup:?}{social:?}{import:?}");
        assert!(!printed.contains("s3cr3t"), "{printed}");
    }
}
