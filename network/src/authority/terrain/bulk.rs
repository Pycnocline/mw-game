//! 宿主专用的成批写入：物理与爆炸一次改动成千上万格，不走逐行文本。
//!
//! 载荷按区块分组，方块直接用存档编号。整批先预检再落地，任何一项不成立都不改状态，
//! 与多行 `place` 的约定相同。外部玩家只能走文本命令。

use super::*;

/// 载荷首字节；文本命令以字母开头，驻留变化用 0 与 1，互不相撞。
pub(super) const TAG: u8 = 2;
/// 获准成批写入的写者：物理、爆炸与工程单位，都经 `land_bulk` 提交。
pub(in crate::authority) const HOST_WRITER: u64 = crate::authority::writers::WORLD;

/// 按区块分组的改动，每项是区块内位置与存档方块编号，依次生效。
pub(in crate::authority) type ChunkEdits = BTreeMap<ChunkPos, Vec<(LocalPos, BlockId)>>;

/// 把世界坐标的改动按区块分组，组内保持原来的先后。
pub(in crate::authority) fn group(sets: &[([i32; 3], BlockId)]) -> ChunkEdits {
    let mut out = ChunkEdits::new();
    for &(p, id) in sets {
        let [cx, cy, cz] = p.map(|v| v.div_euclid(CHUNK_SIZE));
        let [x, y, z] = p.map(|v| v.rem_euclid(CHUNK_SIZE) as u8);
        out.entry(ChunkPos::new(cx, cy, cz))
            .or_default()
            .push((LocalPos::new(x, y, z), id));
    }
    out
}

/// 编成地形命令的载荷，由 [`HOST_WRITER`] 提交。
pub(in crate::authority) fn encode(edits: &ChunkEdits) -> Vec<u8> {
    let mut w = Writer::new();
    w.u8(TAG).u32(edits.len() as u32);
    for (pos, cells) in edits {
        w.u32(pos.x as u32).u32(pos.y as u32).u32(pos.z as u32);
        w.u32(cells.len() as u32);
        for (at, id) in cells {
            w.u32(at.index() as u32).u32(id.0);
        }
    }
    w.finish()
}

/// 成批载荷涉及的区块；不是成批载荷时为空。崩溃重放先按它补载区块。
pub(in crate::authority) fn chunks(payload: &[u8]) -> Result<Vec<ChunkPos>, String> {
    let Some((&TAG, body)) = payload.split_first() else {
        return Ok(Vec::new());
    };
    let mut r = Reader::new(body);
    let mut out = Vec::new();
    for _ in 0..r.u32()? {
        let at = [r.u32()?, r.u32()?, r.u32()?].map(|v| v as i32);
        out.push(ChunkPos::new(at[0], at[1], at[2]));
        for _ in 0..r.u32()? {
            r.u32()?;
            r.u32()?;
        }
    }
    Ok(out)
}

impl TerrainSystem {
    /// 落地一批改动，回执是累计放置次数。
    pub(super) fn bulk(&mut self, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let edits = self.decode_bulk(bytes)?;
        let total = edits.values().map(|cells| cells.len() as u64).sum();
        let placements = self.placements.checked_add(total).ok_or("放置计数溢出")?;
        for (pos, cells) in edits {
            let chunk = self.chunks.get_mut(&pos).ok_or("区块未加载")?;
            let origin = pos.origin();
            for (at, id) in cells {
                let old = chunk.set(at, id);
                if old != id {
                    self.fresh.push(TerrainEvent::Edited {
                        at: origin.offset([at.x, at.y, at.z].map(i32::from)),
                        old,
                        new: id,
                    });
                }
            }
            self.snapshot_dirty.insert(pos);
        }
        self.placements = placements;
        Ok(placements.to_le_bytes().to_vec())
    }

    fn decode_bulk(&self, bytes: &[u8]) -> Result<ChunkEdits, String> {
        let mut r = Reader::new(bytes);
        let mut out = ChunkEdits::new();
        for _ in 0..r.u32()? {
            let pos = ChunkPos::new(r.u32()? as i32, r.u32()? as i32, r.u32()? as i32);
            if !self.chunks.contains_key(&pos) {
                return Err(format!("区块未加载：{pos:?}"));
            }
            let mut cells = Vec::new();
            for _ in 0..r.u32()? {
                let (at, id) = (r.u32()? as usize, r.u32()?);
                if at >= CHUNK_VOLUME || id as usize >= self.names.names().len() {
                    return Err("成批写入的位置或方块编号越界".into());
                }
                cells.push((LocalPos::from_index(at), BlockId(id)));
            }
            if out.insert(pos, cells).is_some() {
                return Err(format!("成批写入里区块重复：{pos:?}"));
            }
        }
        if !r.is_empty() {
            return Err("成批写入的载荷过长".into());
        }
        Ok(out)
    }
}
