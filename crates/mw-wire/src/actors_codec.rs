//! Canonical wire encoding and decoding for actor kind tables and incremental deltas.

use crate::actors::{ActorDeltaBatch, ActorKindTable, WireActorDelta};
use crate::codec::{bytes, coords, put, Input};
use crate::{WireError, WireError::*};

/// Encode an [`ActorKindTable`] payload in canonical varint order.
pub fn encode_actor_table(table: &ActorKindTable) -> Vec<u8> {
    let mut out = Vec::new();
    put(&mut out, table.base_len.into());
    put(&mut out, table.names.len() as u64);
    for name in &table.names {
        bytes(&mut out, name.as_bytes());
    }
    out
}

/// Decode an [`ActorKindTable`] payload, rejecting truncated, empty-name, invalid UTF-8, or trailing bytes.
pub fn decode_actor_table(payload: &[u8]) -> Result<ActorKindTable, WireError> {
    let mut input = Input::new(payload)?;
    let base_len = input.small()?;
    let count = input.small()?;
    base_len.checked_add(count).ok_or(BadPalette)?;
    if count as usize > input.0.len() {
        return Err(Truncated);
    }
    let mut names = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let name = std::str::from_utf8(input.bytes()?).map_err(|_| BadPalette)?;
        if name.is_empty() {
            return Err(BadPalette);
        }
        names.push(name.to_owned());
    }
    input.end()?;
    Ok(ActorKindTable { base_len, names })
}

fn encode_zigzag_i32(out: &mut Vec<u8>, value: i32) {
    put(out, ((value << 1) ^ (value >> 31)) as u32 as u64);
}

fn decode_zigzag_i32(input: &mut Input<'_>) -> Result<i32, WireError> {
    let n = input.small()?;
    Ok((n >> 1) as i32 ^ -((n & 1) as i32))
}

/// Encode an [`ActorDeltaBatch`] payload in canonical varint order.
pub fn encode_actor_deltas(batch: &ActorDeltaBatch) -> Vec<u8> {
    let mut out = Vec::new();
    put(&mut out, batch.base_rev);
    put(&mut out, batch.new_rev);
    put(&mut out, batch.deltas.len() as u64);
    for delta in &batch.deltas {
        match *delta {
            WireActorDelta::Spawned {
                id,
                kind_slot,
                pos_mm,
                vel_mm_s,
                yaw_mdeg,
            } => {
                out.push(0);
                put(&mut out, id);
                put(&mut out, kind_slot.into());
                coords(&mut out, pos_mm);
                coords(&mut out, vel_mm_s);
                encode_zigzag_i32(&mut out, yaw_mdeg);
            }
            WireActorDelta::Moved {
                id,
                pos_mm,
                vel_mm_s,
                yaw_mdeg,
            } => {
                out.push(1);
                put(&mut out, id);
                coords(&mut out, pos_mm);
                coords(&mut out, vel_mm_s);
                encode_zigzag_i32(&mut out, yaw_mdeg);
            }
            WireActorDelta::Removed { id } => {
                out.push(2);
                put(&mut out, id);
            }
        }
    }
    out
}

/// Decode an [`ActorDeltaBatch`] payload, rejecting out-of-range kind slots against `table_len`.
pub fn decode_actor_deltas(payload: &[u8], table_len: u32) -> Result<ActorDeltaBatch, WireError> {
    let mut input = Input::new(payload)?;
    let base_rev = input.num()?;
    let new_rev = input.next_rev(base_rev)?;
    let count = input.small()? as usize;
    if count > input.0.len() / 2 {
        return Err(Truncated);
    }
    let mut deltas = Vec::with_capacity(count);
    for _ in 0..count {
        let tag = input.byte()?;
        let id = input.num()?;
        deltas.push(match tag {
            0 => WireActorDelta::Spawned {
                id,
                kind_slot: input.block(table_len)?,
                pos_mm: input.coords()?,
                vel_mm_s: input.coords()?,
                yaw_mdeg: decode_zigzag_i32(&mut input)?,
            },
            1 => WireActorDelta::Moved {
                id,
                pos_mm: input.coords()?,
                vel_mm_s: input.coords()?,
                yaw_mdeg: decode_zigzag_i32(&mut input)?,
            },
            2 => WireActorDelta::Removed { id },
            _ => return Err(BadKind(tag)),
        });
    }
    input.end()?;
    Ok(ActorDeltaBatch {
        base_rev,
        new_rev,
        deltas,
    })
}
