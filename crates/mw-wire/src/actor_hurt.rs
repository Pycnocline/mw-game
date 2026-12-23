//! Versioned actor hurt-sequence snapshot codec (`actor_hurt` sub-query on `MWE1`).
//!
//! Keeps `MWA2` byte-for-byte compatible while replicating per-actor `hurt_seq: u16`
//! counters for authorized observers across any damage source.

use crate::WireError;

/// Current wire version for the actor hurt-sequence payload.
pub const ACTOR_HURT_VERSION: u16 = 1;
/// Hard cap on entries per reply so untrusted lengths cannot allocate unbounded memory.
pub const MAX_ACTOR_HURT_ENTRIES: usize = 65_536;
/// Fixed byte size of the header (`version: u16` + `count: u32`).
const HEADER_BYTES: usize = 6;
/// Fixed byte size of one entry (`id: u64` + `hurt_seq: u16`).
const ENTRY_BYTES: usize = 10;

/// One actor's replicated hurt counter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ActorHurtEntry {
    /// World-unique actor identifier.
    pub id: u64,
    /// Monotonic wrapping hurt counter incremented on every damage event.
    pub hurt_seq: u16,
}

/// Encodes `entries` in canonical little-endian format with [`ACTOR_HURT_VERSION`].
pub fn encode_actor_hurts(entries: &[ActorHurtEntry]) -> Result<Vec<u8>, WireError> {
    if entries.len() > MAX_ACTOR_HURT_ENTRIES {
        return Err(WireError::TooLarge(entries.len()));
    }
    let mut out = Vec::with_capacity(HEADER_BYTES + entries.len() * ENTRY_BYTES);
    out.extend_from_slice(&ACTOR_HURT_VERSION.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for entry in entries {
        out.extend_from_slice(&entry.id.to_le_bytes());
        out.extend_from_slice(&entry.hurt_seq.to_le_bytes());
    }
    Ok(out)
}

/// Decodes a versioned actor hurt-sequence payload, rejecting version mismatches,
/// truncation, oversized counts, and trailing bytes.
pub fn decode_actor_hurts(bytes: &[u8]) -> Result<Vec<ActorHurtEntry>, WireError> {
    let head = bytes.get(..HEADER_BYTES).ok_or(WireError::Truncated)?;
    let version = u16::from_le_bytes([head[0], head[1]]);
    if version != ACTOR_HURT_VERSION {
        return Err(WireError::BadVersion(version));
    }
    let count = u32::from_le_bytes([head[2], head[3], head[4], head[5]]) as usize;
    if count > MAX_ACTOR_HURT_ENTRIES {
        return Err(WireError::TooLarge(count));
    }
    let expected = HEADER_BYTES
        .checked_add(
            count
                .checked_mul(ENTRY_BYTES)
                .ok_or(WireError::TooLarge(count))?,
        )
        .ok_or(WireError::TooLarge(count))?;
    if bytes.len() < expected {
        return Err(WireError::Truncated);
    }
    if bytes.len() > expected {
        return Err(WireError::TooLarge(bytes.len()));
    }
    let mut out = Vec::with_capacity(count);
    let mut offset = HEADER_BYTES;
    for _ in 0..count {
        let id = u64::from_le_bytes(bytes[offset..offset + 8].try_into().expect("8 bytes"));
        let hurt_seq = u16::from_le_bytes([bytes[offset + 8], bytes[offset + 9]]);
        out.push(ActorHurtEntry { id, hurt_seq });
        offset += ENTRY_BYTES;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_empty_and_populated_entries() {
        let empty = encode_actor_hurts(&[]).unwrap();
        assert_eq!(decode_actor_hurts(&empty).unwrap(), Vec::new());

        let entries = vec![
            ActorHurtEntry { id: 1, hurt_seq: 1 },
            ActorHurtEntry {
                id: 42,
                hurt_seq: u16::MAX,
            },
        ];
        let encoded = encode_actor_hurts(&entries).unwrap();
        assert_eq!(decode_actor_hurts(&encoded).unwrap(), entries);
    }

    #[test]
    fn rejects_bad_version_truncation_and_trailing_bytes() {
        let entries = [ActorHurtEntry { id: 7, hurt_seq: 3 }];
        let mut bad_ver = encode_actor_hurts(&entries).unwrap();
        bad_ver[0] = 2;
        assert_eq!(decode_actor_hurts(&bad_ver), Err(WireError::BadVersion(2)));

        let mut short = encode_actor_hurts(&entries).unwrap();
        short.pop();
        assert_eq!(decode_actor_hurts(&short), Err(WireError::Truncated));

        let mut extra = encode_actor_hurts(&entries).unwrap();
        extra.push(0);
        assert!(matches!(
            decode_actor_hurts(&extra),
            Err(WireError::TooLarge(_))
        ));

        let mut huge = vec![0u8; HEADER_BYTES];
        huge[..2].copy_from_slice(&ACTOR_HURT_VERSION.to_le_bytes());
        huge[2..6].copy_from_slice(&(MAX_ACTOR_HURT_ENTRIES as u32 + 1).to_le_bytes());
        assert!(matches!(
            decode_actor_hurts(&huge),
            Err(WireError::TooLarge(_))
        ));
    }
}
