//! The checksum detects accidental corruption. Storage access control belongs to the host.
use crate::AuthError;
use serde::{de::DeserializeOwned, Serialize};
use sha2::{Digest, Sha256};

pub(crate) fn encode<T: Serialize>(kind: u8, state: &T) -> Vec<u8> {
    let mut out = vec![1, kind];
    serde_json::to_writer(&mut out, state).expect("ordered integer records");
    out.extend_from_slice(&Sha256::digest(&out));
    out
}
pub(crate) fn decode<T: DeserializeOwned>(kind: u8, bytes: &[u8]) -> Result<T, AuthError> {
    if bytes.len() < 34 {
        return Err(AuthError::Corrupt);
    }
    if bytes[0] != 1 {
        return Err(AuthError::Version);
    }
    let (body, check) = bytes.split_at(bytes.len() - 32);
    if body[1] != kind || &Sha256::digest(body)[..] != check {
        return Err(AuthError::Corrupt);
    }
    serde_json::from_slice(&body[2..]).map_err(|_| AuthError::Corrupt)
}
