//! Shared surface-column store: the game thread publishes, other threads read.
use crate::{BlockSource, WorldColumns};
use mw_map::{Column, MapSource};
use std::collections::HashMap;
use std::sync::Mutex;

/// Blocks per chunk side.
pub const CHUNK: i32 = 16;

const MAGIC: [u8; 2] = *b"CS";
/// Most chunk columns a saved store may claim.
const MAX_COLUMNS: usize = 1 << 20;

/// Bytes are not a valid saved store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodeError;

type Chunk = Box<[Option<Column>; 256]>;

/// Surface columns of chunk columns `(cx, cz)`, written by the thread that owns
/// the world and read by any other (the web gateway). Reads and writes take a
/// short lock; neither touches the world.
#[derive(Default)]
pub struct ColumnStore {
    chunks: Mutex<HashMap<(i32, i32), Chunk>>,
}

impl ColumnStore {
    /// Empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads the 16 x 16 columns of chunk column `(cx, cz)` from `src` and
    /// stores them. Returns true if anything differs from what was stored
    /// before, so the caller knows to mark the map tile dirty. A chunk column
    /// with no loaded column at all is not stored.
    pub fn publish<B: BlockSource + ?Sized>(&self, src: &B, cx: i32, cz: i32, near_y: i32) -> bool {
        let cols = WorldColumns(src);
        let mut fresh: Chunk = Box::new([None; 256]);
        for lz in 0..CHUNK {
            for lx in 0..CHUNK {
                fresh[(lz * CHUNK + lx) as usize] =
                    cols.column(cx * CHUNK + lx, cz * CHUNK + lz, near_y);
            }
        }
        if fresh.iter().all(Option::is_none) {
            return false;
        }
        let mut map = self.chunks.lock().unwrap();
        match map.get(&(cx, cz)) {
            Some(old) if **old == *fresh => false,
            _ => {
                map.insert((cx, cz), fresh);
                true
            }
        }
    }

    /// Forgets a chunk column, for example after its chunks unload and the
    /// host does not want stale ground on the map.
    pub fn forget(&self, cx: i32, cz: i32) {
        self.chunks.lock().unwrap().remove(&(cx, cz));
    }

    /// Stored column at block `(x, z)`.
    pub fn column(&self, x: i32, z: i32) -> Option<Column> {
        let map = self.chunks.lock().unwrap();
        let c = map.get(&(x.div_euclid(CHUNK), z.div_euclid(CHUNK)))?;
        c[(z.rem_euclid(CHUNK) * CHUNK + x.rem_euclid(CHUNK)) as usize]
    }

    /// Bytes of the whole store, sorted by chunk column, so equal stores give
    /// equal bytes. A cell is 1 byte (absent) or 1 + 2 + 3 + 1 bytes; heights
    /// are clamped to `i16`.
    pub fn encode(&self) -> Vec<u8> {
        let map = self.chunks.lock().unwrap();
        let mut keys: Vec<_> = map.keys().copied().collect();
        keys.sort_unstable();
        let mut out = MAGIC.to_vec();
        out.extend_from_slice(&(keys.len() as u32).to_le_bytes());
        for k in keys {
            out.extend_from_slice(&k.0.to_le_bytes());
            out.extend_from_slice(&k.1.to_le_bytes());
            for cell in map[&k].iter() {
                match cell {
                    None => out.push(0),
                    Some(c) => {
                        out.push(1);
                        out.extend_from_slice(
                            &(c.height.clamp(-32768, 32767) as i16).to_le_bytes(),
                        );
                        out.extend_from_slice(&c.color);
                        out.push(c.water);
                    }
                }
            }
        }
        out
    }

    /// Parses [`ColumnStore::encode`] output. Anything malformed is refused.
    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        let n = b.get(MAGIC.len()..MAGIC.len() + 4).ok_or(DecodeError)?;
        if b.get(..MAGIC.len()) != Some(&MAGIC[..]) {
            return Err(DecodeError);
        }
        let count = u32::from_le_bytes(n.try_into().unwrap()) as usize;
        if count > MAX_COLUMNS {
            return Err(DecodeError);
        }
        let mut at = MAGIC.len() + 4;
        let mut take = |len: usize| -> Result<&[u8], DecodeError> {
            let s = b.get(at..at + len).ok_or(DecodeError)?;
            at += len;
            Ok(s)
        };
        let mut map = HashMap::with_capacity(count);
        for _ in 0..count {
            let head = take(8)?;
            let key = (
                i32::from_le_bytes(head[..4].try_into().unwrap()),
                i32::from_le_bytes(head[4..].try_into().unwrap()),
            );
            let mut cells: Chunk = Box::new([None; 256]);
            for cell in cells.iter_mut() {
                match take(1)?[0] {
                    0 => {}
                    1 => {
                        let c = take(6)?;
                        *cell = Some(Column {
                            height: i32::from(i16::from_le_bytes([c[0], c[1]])),
                            color: [c[2], c[3], c[4]],
                            water: c[5],
                        });
                    }
                    _ => return Err(DecodeError),
                }
            }
            if map.insert(key, cells).is_some() {
                return Err(DecodeError);
            }
        }
        if at != b.len() {
            return Err(DecodeError);
        }
        Ok(Self {
            chunks: Mutex::new(map),
        })
    }

    /// Chunk columns that hold ground, sorted. The explored area of the map.
    pub fn explored(&self) -> Vec<(i32, i32)> {
        let mut v: Vec<_> = self.chunks.lock().unwrap().keys().copied().collect();
        v.sort_unstable();
        v
    }

    /// Number of stored chunk columns.
    pub fn len(&self) -> usize {
        self.chunks.lock().unwrap().len()
    }

    /// True when nothing is stored.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
