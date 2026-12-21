//! GTS identifiers of Onboarding (DESIGN §6.5).

use toolkit_gts::gts_id;

/// Resource type of a sign-up: the organization and first user it creates.
pub const SIGNUP_TYPE: &str = gts_id!("vh.votehub.onboarding.signup.v1~");
