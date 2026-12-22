//! Encryption of the secret ballots of a running election (ADR-0006).
//!
//! A ballot is written in the transaction that writes the participation, and a database
//! shows which rows a transaction wrote. So until the election is over the choices are
//! readable only with a key that the database does not hold.

use aws_lc_rs::aead::{AES_256_GCM, Aad, NONCE_LEN, Nonce, RandomizedNonceKey};
use aws_lc_rs::digest::{SHA256, digest};
use uuid::Uuid;
use vh_ballot_box_sdk::models::Choice;

use crate::domain::ports::StoreError;

/// Ballots are filled up to a multiple of this many bytes: their length must not tell
/// how many options were chosen.
const BLOCK: usize = 4096;

/// The key of a deployment. No `Debug`.
pub struct BallotSeal(RandomizedNonceKey);

impl BallotSeal {
    /// The key made from `secret`, a long random text.
    ///
    /// # Errors
    /// When the key cannot be set up.
    pub fn new(secret: &str) -> anyhow::Result<Self> {
        let key = digest(&SHA256, secret.as_bytes());
        RandomizedNonceKey::new(&AES_256_GCM, key.as_ref())
            .map(Self)
            .map_err(|_| anyhow::anyhow!("the ballot sealing key cannot be used"))
    }

    /// The choices as nonce, ciphertext and tag. They open only for the same election.
    pub(super) fn seal(
        &self,
        election_id: Uuid,
        choices: &[Choice],
    ) -> Result<Vec<u8>, StoreError> {
        let mut text = serde_json::to_vec(choices).map_err(|_| unusable("sealed"))?;
        // JSON may end in spaces.
        text.resize(text.len().next_multiple_of(BLOCK), b' ');
        let nonce = self
            .0
            .seal_in_place_append_tag(Aad::from(election_id.as_bytes()), &mut text)
            .map_err(|_| unusable("sealed"))?;
        Ok([nonce.as_ref().as_slice(), &text].concat())
    }

    /// What [`Self::seal`] was given.
    pub(super) fn open(&self, election_id: Uuid, sealed: &[u8]) -> Result<Vec<Choice>, StoreError> {
        let (nonce, text) = sealed
            .split_at_checked(NONCE_LEN)
            .ok_or_else(|| unusable("opened"))?;
        let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| unusable("opened"))?;
        let mut text = text.to_vec();
        let text = self
            .0
            .open_in_place(nonce, Aad::from(election_id.as_bytes()), &mut text)
            .map_err(|_| unusable("opened"))?;
        serde_json::from_slice(text).map_err(|_| unusable("opened"))
    }
}

/// Says nothing of the ballot.
fn unusable(what: &str) -> StoreError {
    StoreError::Failed(format!(
        "a secret ballot could not be {what}: is ballot-box.sealing_key the one it was cast with?"
    ))
}

#[cfg(test)]
#[path = "seal_tests.rs"]
mod seal_tests;
