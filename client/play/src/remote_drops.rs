//! 远端掉落物元数据、防复活版本水位与随舱局部渲染查询。

use crate::remote_life::{chunk, RemoteDrop, RemoteLife};
use mw_mod_drops::ItemDrop;
use mw_world::ChunkPos;

/// 单个远端掉落物的本地跟踪记录（供随舱局部渲染与旧帧防复活查询）。
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) struct RemoteDropEntry {
    pub(crate) chunk: ChunkPos,
    pub(crate) version: u64,
    pub(crate) time_ms: u64,
    pub(crate) dim: String,
    pub(crate) space_id: Option<u32>,
    pub(crate) frame: String,
    pub(crate) local_pos_mm: [i32; 3],
    pub(crate) drop: ItemDrop,
}

pub(crate) fn replace_chunk_drops(
    state: &mut RemoteLife,
    pos: ChunkPos,
    revision: u64,
    items: &mw_items::ItemRegistry,
    drops: impl IntoIterator<Item = RemoteDrop>,
    watch: Option<([i32; 3], u32)>,
) -> Vec<(u64, u32)> {
    let mut old = Vec::new();
    let mut removed = Vec::new();
    state.drops.retain(|&id, (p, _, pile)| {
        if *p != pos {
            return true;
        }
        if watch.is_some_and(|(at, range)| {
            (0..3).all(|i| at[i].abs_diff(pile.pos[i].floor() as i32) <= range)
        }) {
            old.push((id, pile.count));
        }
        state.drop_meta.remove(&id);
        removed.push(id);
        false
    });
    let mut seen = std::collections::BTreeSet::new();
    for d in drops {
        let ver = d.version.max(revision);
        if chunk(d.pos_mm) != pos
            || state.drop_high_water.get(&d.id).is_some_and(|&hw| hw > ver)
            || state.drops.get(&d.id).is_some_and(|(_, r, _)| *r >= ver)
        {
            continue;
        }
        let key = d.item.strip_prefix("base:").unwrap_or(&d.item);
        let item = items.id(key).map_or(u32::MAX, |id| id.0);
        let drop = ItemDrop {
            id: d.id,
            pos: d.pos_mm.map(|n| n as f32 / 1000.),
            vel: [0.; 3],
            item,
            count: d.count,
            age: 0.,
            delay: 0.,
        };
        seen.insert(d.id);
        state.drop_high_water.insert(d.id, ver);
        state.drops.insert(d.id, (pos, ver, drop));
        state.drop_meta.insert(
            d.id,
            RemoteDropEntry {
                chunk: pos,
                version: ver,
                time_ms: d.time_ms,
                dim: d.dim,
                space_id: d.space_id,
                frame: d.frame,
                local_pos_mm: d.local_pos_mm,
                drop,
            },
        );
    }
    for id in removed {
        if !seen.contains(&id) {
            state
                .drop_high_water
                .entry(id)
                .and_modify(|v| *v = (*v).max(revision))
                .or_insert(revision);
        }
    }
    old
}
