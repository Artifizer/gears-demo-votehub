//! Resource errors of the Onboarding contract (RFC 9457 problem details).

use toolkit_canonical_errors::resource_error;

/// Errors about a sign-up (`gts.vh.votehub.onboarding.signup.v1~`).
#[resource_error(gts_id!("vh.votehub.onboarding.signup.v1~"))]
pub struct SignupResourceError;

/// Errors about an invitation (`gts.vh.votehub.onboarding.invitation.v1~`).
#[resource_error(gts_id!("vh.votehub.onboarding.invitation.v1~"))]
pub struct InvitationResourceError;
