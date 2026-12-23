//! 人站在载具旁边的地上时，换到载具坐标里的位置，以及中间有没有隔着地形。

use super::act_terrain::LocalTerrain;
use super::state::AuthorityState;
use anyhow::{anyhow, Context, Result};
use mw_actions::reach::{check_sight_shaped, Sight};
use mw_mod_terrain::TerrainRead;
use mw_runtime::action::Reject;
use mw_space_store::SpaceKey;
use mw_world::state::Aabb;

/// 眼睛离脚底多高。
const EYE: f32 = 1.62;

/// 基础规则的拒绝换成给玩家看的话。
pub(super) fn explain(why: Reject) -> anyhow::Error {
    match why {
        Reject::NoSpace { .. } => anyhow!("背包满了，先腾个位置"),
        Reject::OutOfReach => anyhow!("太远了"),
        Reject::NoLineOfSight => anyhow!("被挡住了"),
        Reject::WrongTool => anyhow!("这件工具挖不动"),
        other => anyhow!("{other}"),
    }
}

/// 站在主世界 `world` 的人在载具坐标里的脚底。眼睛的位置要对，所以先换眼睛再减去眼高。
pub(super) fn beside(st: &AuthorityState, key: SpaceKey, world: [f32; 3]) -> Result<[f32; 3]> {
    let eye = [world[0], world[1] + EYE, world[2]].map(f64::from);
    let inner = st.decks.point_in(key, eye).context("没有这辆载具")?;
    let inner = inner.map(|v| v as f32);
    Ok([inner[0], inner[1] - EYE, inner[2]])
}

/// 主世界 `a` 到 `b` 之间的方块。
pub(super) fn ground(st: &AuthorityState, a: [i32; 3], b: [i32; 3]) -> Result<LocalTerrain> {
    let lo = std::array::from_fn(|i| a[i].min(b[i]));
    let hi = std::array::from_fn(|i| a[i].max(b[i]));
    let snapshot = st.terrain_snapshot()?;
    let table = &st.block_table;
    Ok(LocalTerrain::gather(
        snapshot,
        table,
        &st.chunk_revs,
        lo,
        hi,
    ))
}

/// 人和载具上被点的那一格（此刻在主世界的 `spot`）之间没有隔着地形。
pub(super) fn in_sight(st: &AuthorityState, feet: [f32; 3], spot: [i32; 3]) -> Result<()> {
    let eye = [feet[0], feet[1] + EYE, feet[2]];
    let terrain = ground(st, eye.map(|v| v.floor() as i32), spot)?;
    let boxes = |p: [i32; 3]| match p == spot {
        true => vec![Aabb::FULL],
        false => terrain.sight_boxes(p),
    };
    check_sight_shaped(eye, spot, Sight::Block, &boxes).map_err(explain)
}
