//! 核对一次动作要拷贝多大一片地形。

use super::act_terrain::LocalTerrain;
use super::block_table::BlockTable;
use super::terrain::TerrainSnapshot;
use mw_world::{body, BlockId, ChunkPos, LocalPos, CHUNK_SIZE};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 粗筛：目标格中心距脚底任一轴是否都在触达距离（含加成与余量）内，用于提前拒绝并限制地形拷贝范围。
pub(super) fn within_coarse_reach(feet: [f64; 3], cells: &[[i32; 3]], bonus: u32) -> bool {
    let reach = f64::from(mw_actions::reach::block_reach()) + f64::from(bonus) + 3.0;
    cells
        .iter()
        .all(|c| (0..3).all(|k| (f64::from(c[k]) + 0.5 - feet[k]).abs() <= reach))
}

/// 截取脚底 `feet`、各目标格 `cells` 和改接的那一格 `joined` 周围的地形。碰到、隔着或手里拿着整机时放宽到整机最远的一格，平时只留小件的余量。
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
    let span = |k: usize, tall: i32| {
        cells
            .iter()
            .chain(joined.as_ref().map(|(at, _)| at))
            .map(move |c| c[k])
            .chain([feet[k], feet[k] + tall])
    };
    let tall = [0, 3, 0];
    let lo: [i32; 3] = std::array::from_fn(|k| span(k, tall[k]).min().unwrap_or(0));
    let hi: [i32; 3] = std::array::from_fn(|k| span(k, tall[k]).max().unwrap_or(0));
    // 隔着整机的空隙看过去时，要找到它的主格才知道哪里是空的。
    let mut between = (lo[0]..=hi[0])
        .flat_map(|x| (lo[1]..=hi[1]).flat_map(move |y| (lo[2]..=hi[2]).map(move |z| [x, y, z])));
    let big = held.is_some_and(whole) || between.any(|c| at(&c).is_some_and(whole));
    // 点在一角时，另一角可能在整机两倍远处。
    let pad = if big { 2 * body::SPAN } else { 2 * body::REACH };
    let (lo, hi) = (lo.map(|v| v - pad), hi.map(|v| v + pad));
    let mut out = LocalTerrain::gather(snapshot, table, revs, lo, hi);
    out.joined = joined;
    out
}

#[cfg(test)]
mod tests {
    use super::within_coarse_reach;

    #[test]
    fn coarse_reach_includes_reach_bonus_and_rejects_non_finite() {
        let feet = [0.0, 0.0, 0.0];
        // 无加成时 5.0 + 3.0 = 8.0，y=8 中心 8.5 被拒。
        assert!(!within_coarse_reach(feet, &[[0, 8, 0]], 0));
        // 佩戴触达加成饰品（+2）时 5.0 + 2.0 + 3.0 = 10.0，y=8 中心 8.5 放行。
        assert!(within_coarse_reach(feet, &[[0, 8, 0]], 2));
        // 超出加成后范围仍拒绝。
        assert!(!within_coarse_reach(feet, &[[0, 10, 0]], 2));
        // 非有限坐标必须拒绝，不得放行。
        assert!(!within_coarse_reach([f64::NAN, 0.0, 0.0], &[[0, 0, 0]], 2));
    }
}
