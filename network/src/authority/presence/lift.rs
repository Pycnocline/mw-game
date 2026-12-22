//! 升降台位移的核对：同一纵列里最近的两块升降台之间允许一步到位，不占速度预算。
//!
//! 移动由客户端发起并报明方向：跳跃只认上行，潜行只认下行，没报方向不认。
//! 另核对上一次认可的位置站在一块升降台上（或刚从它起跳），新位置落在同一纵列里该方向最近的另一块上。

use super::super::{state::AuthorityState, TerrainSnapshot, TERRAIN_ID};
use mw_items::tools_utility_blocks_later::LIFT_MAX_SPAN;
use mw_wire::LiftDir;
use mw_world::BlockPos;

/// 两次上报之间的水平偏移上限（待平衡）。
const MAX_DRIFT: f32 = 1.5;
/// 脚底比升降台所在格底面高出多少仍算在这块台上：薄板厚度加一次起跳。
const ABOVE_PAD: f32 = 2.25;

fn on_pad(feet_y: f32, pad_y: i32) -> bool {
    let up = feet_y - pad_y as f32;
    (-0.01..=ABOVE_PAD).contains(&up)
}

/// `from` 到 `to` 是否是一次按 `dir` 方向的合法升降台位移。
pub(super) fn lift_hop(
    st: &AuthorityState,
    from: [f32; 3],
    to: [f32; 3],
    dir: Option<LiftDir>,
) -> bool {
    let Some(dir) = dir else {
        return false;
    };
    if (to[0] - from[0]).hypot(to[2] - from[2]) > MAX_DRIFT {
        return false;
    }
    let Some((_, terrain)) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) else {
        return false;
    };
    let want = format!("base:{}", mw_mod_blocks::utility::LIFT_PAD);
    let (x, z) = (to[0].floor() as i32, to[2].floor() as i32);
    let pad = |y: i32| {
        let p = BlockPos::new(x, y, z);
        terrain
            .chunks
            .get(&p.chunk())
            .and_then(|c| st.block_names.get(c.get(p.local()).0 as usize))
            == Some(&want)
    };
    // 纵列中心与起点水平相距过远，说明起点不在这一列上。
    if (from[0] - (x as f32 + 0.5)).hypot(from[2] - (z as f32 + 0.5)) > MAX_DRIFT {
        return false;
    }
    let near = |feet: f32| {
        let base = feet.floor() as i32;
        (base - 2..=base).rev().find(|&y| on_pad(feet, y) && pad(y))
    };
    let (Some(src), Some(dst)) = (near(from[1]), near(to[1])) else {
        return false;
    };
    let (lo, hi) = (src.min(dst), src.max(dst));
    let rises = dir == LiftDir::Up;
    src != dst && (dst > src) == rises && hi - lo <= LIFT_MAX_SPAN && !(lo + 1..hi).any(pad)
}
