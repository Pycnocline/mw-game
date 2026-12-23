//! 死亡遗物箱的落点：以服务端权威位姿为中心，找一个有编辑权且为空的格子。
//!
//! 先按单机一致的顺序试脚下格的 3×3×3 邻域（见 [`near`]），没有合适的再向外按“离身体中心近者先”
//! 逐层扩到 [`MAX_RING`]。合格的格子：区块已加载、方块为空气且不实心、没有容器、
//! 且**遇难玩家自己**对所在区块有编辑权（授权按玩家号查，不依赖票据，内部伤害没有票据）。
//!
//! `mw_actions::life::run_life` 的遗物规划只认脚下 3×3×3 邻域里的第一个空格，宿主不改它的规则：
//! 这里先自己选定落点，再用 [`OnlyCell`] 把邻域里其余的格子藏起来，让规划只剩这一格；落点在邻域外时，
//! 以“让落点落进邻域”的位置给规划看（只用于选格，不改玩家状态）。选出的格子与规划结果不符就整条拒绝。

use super::act_terrain::LocalTerrain;
use super::state::AuthorityState;
use mw_mod_terrain::{BlockPos, BreakSpec, TerrainRead};
use mw_session::PlayerId;
use mw_world::{BlockId, AIR};

/// 向外扩展的最大层数（切比雪夫距离，以身体中心为准）。
pub(super) const MAX_RING: i32 = 4;

/// 脚下格的 3×3×3 邻域，顺序与 `mw-actions` 的遗物规划一致，不含玩家自己占的两格。
pub(super) fn near(home: [i32; 3]) -> Vec<[i32; 3]> {
    (0..27)
        .map(|i| [i % 3 - 1, i / 9, (i / 3) % 3 - 1])
        .filter(|d| !(d[0] == 0 && d[2] == 0 && d[1] < 2))
        .filter_map(|d| offset(home, d))
        .collect()
}

fn offset(home: [i32; 3], d: [i32; 3]) -> Option<[i32; 3]> {
    let mut p = home;
    for k in 0..3 {
        p[k] = p[k].checked_add(d[k])?;
    }
    Some(p)
}

/// 候选顺序：先邻域，再各外层（同层按距离平方、再按 y、z、x 升序）。
pub(super) fn order(home: [i32; 3]) -> Vec<[i32; 3]> {
    let mut out = near(home);
    for ring in 2..=MAX_RING {
        let mut shell = Vec::new();
        for dy in -ring..=ring {
            for dz in -ring..=ring {
                for dx in -ring..=ring {
                    let d = [dx, dy + 1, dz];
                    if dx.abs().max(dy.abs()).max(dz.abs()) == ring {
                        shell.push(d);
                    }
                }
            }
        }
        shell.sort_by_key(|d| {
            (
                d[0] * d[0] + (d[1] - 1).pow(2) + d[2] * d[2],
                d[1],
                d[2],
                d[0],
            )
        });
        out.extend(shell.into_iter().filter_map(|d| offset(home, d)));
    }
    out
}

/// 找落点。`terrain` 须覆盖 `home` 周围 [`MAX_RING`] 层以内的已加载区块。
pub(super) fn find(
    st: &AuthorityState,
    player: PlayerId,
    home: [i32; 3],
    terrain: &LocalTerrain,
) -> Option<[i32; 3]> {
    order(home).into_iter().find(|&p| {
        terrain.block(p) == Some(AIR)
            && !terrain.solid(p)
            && st.chests.lookup(p).0.is_none()
            && st
                .grants
                .can_edit_player(player, super::command::chunk_of_block(&p))
    })
}

/// 给规划看的“脚下格”：落点在邻域内就用真实的；否则取一个能让落点落进邻域、且已加载的位置。
pub(super) fn frame(home: [i32; 3], site: [i32; 3], terrain: &LocalTerrain) -> Option<[i32; 3]> {
    if near(home).contains(&site) {
        return Some(home);
    }
    near(site)
        .into_iter()
        .filter(|h| near(*h).contains(&site))
        .find(|h| terrain.block(*h).is_some())
}

/// 只留落点的地形视图：邻域里除落点外的格子读作未加载，规划便只会选这一格。
pub(super) struct OnlyCell {
    inner: LocalTerrain,
    hidden: Vec<[i32; 3]>,
}

impl OnlyCell {
    /// `home` 是给规划看的脚下格，`site` 为 `None` 时邻域里的格子全部藏起来。
    pub(super) fn new(inner: LocalTerrain, home: [i32; 3], site: Option<[i32; 3]>) -> Self {
        let hidden = near(home)
            .into_iter()
            .filter(|p| Some(*p) != site)
            .collect();
        Self { inner, hidden }
    }
}

impl TerrainRead for OnlyCell {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        if self.hidden.contains(&pos) {
            return None;
        }
        self.inner.block(pos)
    }

    fn chunk_rev(&self, chunk: [i32; 3]) -> Option<u64> {
        self.inner.chunk_rev(chunk)
    }

    fn break_spec(&self, block: BlockId) -> Option<BreakSpec> {
        self.inner.break_spec(block)
    }

    fn solid(&self, pos: BlockPos) -> bool {
        !self.hidden.contains(&pos) && self.inner.solid(pos)
    }

    fn selectable(&self, pos: BlockPos) -> bool {
        !self.hidden.contains(&pos) && self.inner.selectable(pos)
    }

    fn sight_boxes(&self, pos: BlockPos) -> Vec<mw_world::state::Aabb> {
        if self.hidden.contains(&pos) {
            return Vec::new();
        }
        self.inner.sight_boxes(pos)
    }

    fn block_id(&self, name: &str) -> Option<BlockId> {
        self.inner.block_id(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbourhood_matches_the_planner_order_and_rings_grow_outward() {
        let home = [10, 20, 30];
        let n = near(home);
        assert_eq!(n.len(), 25);
        assert_eq!(n[0], [9, 20, 29]);
        assert!(!n.contains(&home) && !n.contains(&[10, 21, 30]));
        assert!(n.contains(&[10, 22, 30]), "头顶上方一格仍是候选");
        let all = order(home);
        assert_eq!(&all[..25], &n[..]);
        let dist = |p: &[i32; 3]| {
            (p[0] - 10)
                .abs()
                .max((p[1] - 21).abs())
                .max((p[2] - 30).abs())
        };
        assert!(all[25..].iter().all(|p| dist(p) >= 2));
        assert!(all.windows(2).all(|w| dist(&w[0]) <= dist(&w[1])));
        let mut seen = std::collections::BTreeSet::new();
        assert!(all.iter().all(|p| seen.insert(*p)), "不重复");
    }
}
