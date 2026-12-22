//! 核对一次动作要拷贝多大一片地形。

use super::act_terrain::LocalTerrain;
use super::block_table::BlockTable;
use super::terrain::TerrainSnapshot;
use mw_world::{body, BlockId, ChunkPos, LocalPos, CHUNK_SIZE};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 截取脚底 `feet`、各目标格 `cells` 和改接的那一格 `joined` 周围的地形。碰到或手里拿着整机时放宽到整机最远的一格，平时只留小件的余量。
pub(super) fn around(
    snapshot: &TerrainSnapshot,
    table: &Arc<BlockTable>,
    revs: &BTreeMap<[i32; 3], u64>,
    (cells, feet): (&[[i32; 3]], [i32; 3]),
    (held, joined): (Option<&str>, Option<([i32; 3], BlockId)>),
) -> LocalTerrain {
    let whole = |b: BlockId| table.body(b).is_some();
    let at = |c: &[i32; 3]| {
        let chunk = c.map(|v| v.div_euclid(CHUNK_SIZE));
        let [x, y, z] = c.map(|v| v.rem_euclid(CHUNK_SIZE) as u8);
        let chunk = snapshot
            .chunks
            .get(&ChunkPos::new(chunk[0], chunk[1], chunk[2]))?;
        Some(chunk.get(LocalPos::new(x, y, z)))
    };
    let held = held.and_then(|key| table.id(&format!("base:{key}")).or_else(|| table.id(key)));
    let big = held.is_some_and(whole) || cells.iter().filter_map(at).any(whole);
    // 点在一角时，另一角可能在整机两倍远处。
    let pad = if big { 2 * body::SPAN } else { 2 * body::REACH };
    let span = |k: usize, tall: i32| {
        cells
            .iter()
            .chain(joined.as_ref().map(|(at, _)| at))
            .map(move |c| c[k])
            .chain([feet[k], feet[k] + tall])
    };
    let tall = [0, 3, 0];
    let lo = std::array::from_fn(|k| span(k, tall[k]).min().unwrap_or(0) - pad);
    let hi = std::array::from_fn(|k| span(k, tall[k]).max().unwrap_or(0) + pad);
    let mut out = LocalTerrain::gather(snapshot, table, revs, lo, hi);
    out.joined = joined;
    out
}
