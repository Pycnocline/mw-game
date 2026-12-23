//! Independent 16³ block records. Integers are little-endian. MWCH + version,
//! signed xyz, revision, u16 palette length, u8-length UTF-8 names (air first).
//! V1 uses i32 coordinates and one u16 slot per cell. V2 adds a mode byte, chooses raw or runs
//! (u16 count, u16 slot), and ends in a CRC32 of the preceding bytes.
//! V3 is V2 with 64-bit coordinates in the format of `mw_coord::put`.
//! Coordinates and palette slots are local to the record, never registry ids.

use super::cells::{Cells, Packed};
use super::{bits_for, Chunk};
use crate::{BlockId, BlockRegistry, ChunkPos, NameTable, AIR, CHUNK_VOLUME};
use std::collections::{HashMap, HashSet};
use std::io::{self, ErrorKind, Read};

/// 单条区块记录的字节上限（1 MiB）。
pub const MAX_BYTES: usize = 1024 * 1024;
const VERSION: u8 = if mw_coord::WIDE { 3 } else { 2 };

/// 读出的区块及其位置。
#[derive(Debug)]
pub struct Loaded {
    /// 区块坐标。
    pub pos: ChunkPos,
    /// 区块内容。
    pub chunk: Chunk,
    /// Removed blocks are air in memory. Callers may reject a lossy import.
    pub missing: Vec<String>,
}

fn invalid() -> io::Error {
    io::Error::new(ErrorKind::InvalidData, "invalid chunk record")
}

// Coordinates must round-trip through block space. Bound persisted revisions
// to the signed range so even a record at the limit can still be edited.
fn validate(pos: ChunkPos, revision: u64) -> io::Result<()> {
    if pos.origin().chunk() != pos || revision > i64::MAX as u64 {
        return Err(invalid());
    }
    Ok(())
}

fn checksum(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ ((crc & 1).wrapping_neg() & 0xedb8_8320);
        }
    }
    !crc
}

fn name(out: &mut Vec<u8>, id: BlockId, registry: &dyn BlockRegistry) -> io::Result<()> {
    let name = &registry.def(id).ok_or_else(invalid)?.name;
    if name.is_empty() || name.len() > 240 || registry.lookup(name) != Some(id) {
        return Err(invalid());
    }
    out.push(name.len() as u8);
    out.extend(name.as_bytes());
    Ok(())
}

/// Serialize only live names in first-use order, independent of palette history.
pub fn encode(pos: ChunkPos, chunk: &Chunk, registry: &dyn BlockRegistry) -> io::Result<Vec<u8>> {
    validate(pos, chunk.revision)?;
    let mut bytes = b"MWCH".to_vec();
    bytes.push(VERSION);
    mw_coord::put3(&mut bytes, [pos.x, pos.y, pos.z]);
    bytes.extend(chunk.revision.to_le_bytes());
    let offset = bytes.len();
    bytes.extend([0, 0]);
    let mut palette = HashMap::from([(AIR, 0u16)]);
    name(&mut bytes, AIR, registry)?;
    let mut slots = Vec::with_capacity(CHUNK_VOLUME);
    let mut runs = Vec::new();
    for (_, id) in chunk.iter() {
        let next = palette.len() as u16;
        let slot = *palette.entry(id).or_insert(next);
        if slot == next {
            name(&mut bytes, id, registry)?;
        }
        if slots.last() != Some(&slot) {
            runs.push((0u16, slot));
        }
        runs.last_mut().unwrap().0 += 1;
        slots.push(slot);
    }
    bytes[offset..offset + 2].copy_from_slice(&(palette.len() as u16).to_le_bytes());
    if runs.len() * 2 < CHUNK_VOLUME {
        bytes.push(1);
        for (count, slot) in runs {
            bytes.extend(count.to_le_bytes());
            bytes.extend(slot.to_le_bytes());
        }
    } else {
        bytes.push(0);
        bytes.extend(slots.into_iter().flat_map(u16::to_le_bytes));
    }
    bytes.extend(checksum(&bytes).to_le_bytes());
    Ok(bytes)
}

fn read<const N: usize>(input: &mut &[u8]) -> io::Result<[u8; N]> {
    let mut b = [0; N];
    input.read_exact(&mut b)?;
    Ok(b)
}

fn short(input: &mut &[u8]) -> io::Result<usize> {
    Ok(u16::from_le_bytes(read(input)?) as usize)
}

fn header(bytes: &[u8]) -> io::Result<(u8, &[u8])> {
    if bytes.len() > MAX_BYTES || bytes.get(..4) != Some(b"MWCH") {
        return Err(invalid());
    }
    match bytes.get(4) {
        Some(1) => Ok((1, &bytes[5..])),
        Some(&VERSION) if bytes.len() >= 9 => {
            let (data, crc) = bytes.split_at(bytes.len() - 4);
            if checksum(data).to_le_bytes() != crc {
                return Err(invalid());
            }
            Ok((VERSION, &data[5..]))
        }
        _ => Err(invalid()),
    }
}

/// Load into a new value. A successful V1 import is upgraded on its next write.
pub fn decode(bytes: &[u8], registry: &dyn BlockRegistry) -> io::Result<Loaded> {
    let (version, mut input) = header(bytes)?;
    let [x, y, z] = if version == 1 {
        [read(&mut input)?, read(&mut input)?, read(&mut input)?]
            .map(|b| crate::coord(i32::from_le_bytes(b)))
    } else {
        mw_coord::take3(&mut input).map_err(|_| invalid())?
    };
    let revision = u64::from_le_bytes(read(&mut input)?);
    let pos = ChunkPos::new(x, y, z);
    validate(pos, revision)?;
    let len = short(&mut input)?;
    if !(1..=CHUNK_VOLUME + 1).contains(&len) {
        return Err(invalid());
    }
    let mut names = Vec::with_capacity(len);
    let mut unique = HashSet::new();
    for i in 0..len {
        let [length] = read(&mut input)?;
        if !(1..=240).contains(&length) || input.len() < length as usize {
            return Err(invalid());
        }
        let (raw, rest) = input.split_at(length as usize);
        input = rest;
        let s = std::str::from_utf8(raw).map_err(|_| invalid())?;
        if !unique.insert(s) || (i == 0 && registry.lookup(s) != Some(AIR)) {
            return Err(invalid());
        }
        names.push(s.to_owned());
    }
    let remap = NameTable::from_names(names).remap_to(registry);
    let runs = match version {
        1 => false,
        _ => match read(&mut input)? {
            [0] => false,
            [1] => true,
            _ => return Err(invalid()),
        },
    };
    let mut indices = Vec::with_capacity(CHUNK_VOLUME);
    let mut palette = Vec::new();
    let mut counts = Vec::new();
    let mut slots = HashMap::new();
    let mut filled = 0;
    while filled < CHUNK_VOLUME {
        let count = if runs { short(&mut input)? } else { 1 };
        let slot = short(&mut input)?;
        if count == 0 || filled + count > CHUNK_VOLUME || slot >= len {
            return Err(invalid());
        }
        let id = remap.apply(BlockId(slot as u32));
        let index = *slots.entry(id).or_insert_with(|| {
            counts.push(0);
            palette.push(id);
            palette.len() - 1
        });
        counts[index] += count as u32;
        filled += count;
        indices.resize(filled, index as u16);
    }
    if !input.is_empty() {
        return Err(invalid());
    }
    let data = (palette.len() > 1).then(|| {
        let mut data = Packed::new(bits_for(palette.len()));
        for (i, slot) in indices.into_iter().enumerate() {
            data.set(i, slot as usize);
        }
        Cells::Packed(data)
    });
    Ok(Loaded {
        pos,
        chunk: Chunk {
            data: data.map(std::sync::Arc::new),
            palette,
            counts,
            revision,
        },
        missing: remap.missing().to_vec(),
    })
}
