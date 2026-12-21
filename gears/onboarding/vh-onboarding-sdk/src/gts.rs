//! GTS identifiers of Onboarding (DESIGN §6.5).

use toolkit_gts::gts_id;

/// Resource type of a sign-up: the organization and first user it creates.
pub const SIGNUP_TYPE: &str = gts_id!("vh.votehub.onboarding.signup.v1~");

/// Resource type of an invitation of a user by a tenant administrator.
pub const INVITATION_TYPE: &str = gts_id!("vh.votehub.onboarding.invitation.v1~");

/// Actions the PEP asks for.
pub mod actions {
    /// Invite a user.
    pub const CREATE: &str = "create";
}
