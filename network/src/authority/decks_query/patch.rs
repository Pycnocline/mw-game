//! 一座环的方块怎么发：手里没有的给整份，有旧版的只给变了的格子。
//!
//! `修订 u64 · 0 u8 · Space::pack 的结果（长度 u32 + 字节）`，或
//! `修订 u64 · 1 u8 · 格数 u32 · 每格 [位置 3×i32 · 方块名]`。
use crate::authority::decks::Patch;
use anyhow::{anyhow, ensure, Result};
use mw_save::{Reader, Writer};

/// 一次最多收多少格。
const MAX_CELLS: usize = 1 << 16;

/// 一座环的方块变成了什么样。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeckPatch {
    /// 收下以后手里是哪一版。
    pub revision: u64,
    /// 内容。
    pub change: DeckChange,
}

/// 整份或一部分。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeckChange {
    /// 整份，用 `mw_space_store::Space::unpack` 解开。
    Whole(Vec<u8>),
    /// 变了的格子和现在的方块名。
    Cells(Vec<([i32; 3], String)>),
}

pub(super) fn encode((revision, patch): (u64, Patch), names: &[String]) -> Vec<u8> {
    let mut w = Writer::new();
    w.u64(revision);
    match patch {
        Patch::Whole(bytes) => {
            w.u8(0).bytes(&bytes);
        }
        Patch::Cells(cells) => {
            w.u8(1).u32(cells.len() as u32);
            for (at, block) in cells {
                let name = names.get(block.0 as usize).map_or("", String::as_str);
                w.i32(at.x).i32(at.y).i32(at.z).bytes(name.as_bytes());
            }
        }
    }
    w.finish()
}

impl DeckPatch {
    /// 解码，拒绝超量、截断、不认识的种类和多余字节。
    pub(crate) fn decode(bytes: &[u8]) -> Result<Self> {
        let bad = |e: String| anyhow!("deck patch: {e}");
        let mut r = Reader::new(bytes);
        let revision = r.u64().map_err(bad)?;
        let change = match r.u8().map_err(bad)? {
            0 => DeckChange::Whole(r.bytes().map_err(bad)?.to_vec()),
            1 => {
                let count = r.u32().map_err(bad)? as usize;
                ensure!(count <= MAX_CELLS, "too many ring cells");
                let mut cells = Vec::new();
                for _ in 0..count {
                    let mut at = [0; 3];
                    for v in &mut at {
                        *v = r.i32().map_err(bad)?;
                    }
                    let name = std::str::from_utf8(r.bytes().map_err(bad)?)?;
                    cells.push((at, name.to_owned()));
                }
                DeckChange::Cells(cells)
            }
            kind => return Err(anyhow!("deck patch: unknown kind {kind}")),
        };
        ensure!(r.is_empty(), "trailing deck patch bytes");
        Ok(Self { revision, change })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{BlockId, BlockPos};
    use std::sync::Arc;

    #[test]
    fn both_kinds_round_trip_and_bad_bytes_are_refused() {
        let names = ["base:air", "base:stone"].map(String::from);
        let at = BlockPos::new(479, -2, 7);
        let cells = encode((9, Patch::Cells(vec![(at, BlockId(1))])), &names);
        let want = DeckChange::Cells(vec![([479, -2, 7], names[1].clone())]);
        let got = DeckPatch::decode(&cells).unwrap();
        assert_eq!((got.revision, got.change), (9, want));
        let whole = encode((1, Patch::Whole(Arc::new(vec![4, 5]))), &names);
        let got = DeckPatch::decode(&whole).unwrap();
        assert_eq!(got.change, DeckChange::Whole(vec![4, 5]));
        for bytes in [cells, whole] {
            assert!(DeckPatch::decode(&bytes[..bytes.len() - 1]).is_err());
            assert!(DeckPatch::decode(&[bytes, vec![0]].concat()).is_err());
        }
    }
}
