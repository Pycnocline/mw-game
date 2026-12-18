use crate::{codec, AuthError};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub const CODE_LEN: usize = 8;
pub const CODE_TTL_MS: u64 = 300_000;
pub const MAX_OPEN_CODES: usize = 3;
const ALPHABET: &[u8; 32] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    account: u64,
    issued: u64,
    used: bool,
    expired: bool,
}
#[derive(Default)]
pub struct PairCodes {
    entries: BTreeMap<[u8; 32], Entry>,
}

impl PairCodes {
    pub fn new() -> Self {
        Self::default()
    }
    /// If the supplied value collides, retry with fresh randomness. A used code
    /// cannot be re-issued within its lifetime, even to a different player.
    pub fn issue(&mut self, account: u64, rand: u64, now_ms: u64) -> Result<String, AuthError> {
        let count = self
            .entries
            .values()
            .filter(|e| {
                e.account == account && !e.used && now_ms.saturating_sub(e.issued) < CODE_TTL_MS
            })
            .count();
        if count >= MAX_OPEN_CODES {
            return Err(AuthError::TooManyCodes);
        }
        let code: String = (0..CODE_LEN)
            .rev()
            .map(|i| ALPHABET[((rand >> (i * 5)) & 31) as usize] as char)
            .collect();
        let key = Sha256::digest(code.as_bytes()).into();
        if self
            .entries
            .get(&key)
            .is_some_and(|e| now_ms.saturating_sub(e.issued) < CODE_TTL_MS)
        {
            return Err(AuthError::CodeCollision);
        }
        self.entries.insert(
            key,
            Entry {
                account,
                issued: now_ms,
                used: false,
                expired: false,
            },
        );
        Ok(code)
    }
    pub fn redeem(&mut self, code: &str, now_ms: u64) -> Result<u64, AuthError> {
        if code.len() != CODE_LEN || !code.is_ascii() {
            return Err(AuthError::Unknown);
        }
        let key: [u8; 32] = Sha256::digest(code.to_ascii_uppercase().as_bytes()).into();
        let entry = self.entries.get_mut(&key).ok_or(AuthError::Unknown)?;
        if entry.used {
            return Err(AuthError::CodeUsed);
        }
        let age = now_ms
            .checked_sub(entry.issued)
            .ok_or(AuthError::TimeWentBack)?;
        if entry.expired || age >= CODE_TTL_MS {
            entry.expired = true;
            return Err(AuthError::CodeExpired);
        }
        entry.used = true;
        Ok(entry.account)
    }
    /// After pruning an expired code, redemption returns Unknown.
    pub fn prune(&mut self, now_ms: u64) {
        self.entries
            .retain(|_, e| now_ms.saturating_sub(e.issued) < CODE_TTL_MS);
    }
    pub fn encode(&self) -> Vec<u8> {
        codec::encode(b'P', &self.entries.iter().collect::<Vec<_>>())
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, AuthError> {
        let records: Vec<([u8; 32], Entry)> = codec::decode(b'P', bytes)?;
        let mut entries = BTreeMap::new();
        let mut open = BTreeMap::<u64, Vec<u64>>::new();
        for (key, e) in records {
            if e.used && e.expired {
                return Err(AuthError::Corrupt);
            }
            if !e.used {
                open.entry(e.account).or_default().push(e.issued)
            }
            if entries.insert(key, e).is_some() {
                return Err(AuthError::Corrupt);
            }
        }
        for times in open.values_mut() {
            times.sort_unstable();
            if times
                .windows(MAX_OPEN_CODES + 1)
                .any(|w| w[MAX_OPEN_CODES] - w[0] < CODE_TTL_MS)
            {
                return Err(AuthError::Corrupt);
            }
        }
        Ok(Self { entries })
    }
}
