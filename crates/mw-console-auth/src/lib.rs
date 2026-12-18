//! Pairing and device state. The caller supplies both time and fresh random inputs.
//! Persist a successful exchange before delivering its token. Never log the input bytes.
#![forbid(unsafe_code)]
mod codec;
mod devices;
mod pairing;

pub use devices::*;
pub use pairing::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthError {
    Unknown,
    TooManyCodes,
    CodeUsed,
    CodeExpired,
    CodeCollision,
    TooManyDevices,
    NameTooLong,
    DuplicateToken,
    Exhausted,
    Revoked,
    ExpiredIdle,
    ExpiredAge,
    TimeWentBack,
    Version,
    Corrupt,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TokenHash(pub [u8; 32]);
impl TokenHash {
    pub fn of(token: &[u8; 32]) -> Self {
        Self(Sha256::digest(token).into())
    }
    pub fn short(&self) -> String {
        let [a, b, c, d, ..] = self.0;
        format!("{a:02x}{b:02x}{c:02x}{d:02x}")
    }
}
impl fmt::Debug for TokenHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.short())
    }
}
