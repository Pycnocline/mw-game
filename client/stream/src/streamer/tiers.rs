//! 视距与粗细层级：运行中改范围，玩家走动时换步长，细区块与粗区块的接缝。

use super::jobs::neighbours;
use super::*;
use crate::lod::step_for;

impl ChunkStreamer {
    /// 运行中改视距和细节距离：水平半径和粗网格环一起换，下一次 `update` 起生效，
    /// 已加载的区块按新环重新网格化，超出新半径的区块随后卸载。
    /// 创建时没有开粗网格的流式加载保持关闭。
    pub fn set_view(&mut self, radius_h: i32, detail: i32) {
        let radius_h = radius_h.max(2);
        self.cfg.radius_h = radius_h;
        self.cfg.lod = if self.lod_enabled {
            crate::lod::rings_for(radius_h, detail)
        } else {
            Vec::new()
        };
        self.loader.radius_h = radius_h;
        self.refresh_load_offsets();
        self.load_cursor = 0;
        self.tiered_at = ChunkPos::new(Coord::MIN, 0, 0);
        // 视距变了要马上重新规划，不等节流的间隔。
        self.planned_at = ChunkPos::new(Coord::MIN, 0, 0);
    }

    /// 运行中改竖直半径，下一次 `update` 起生效。
    pub fn set_vertical(&mut self, radius_v: i32) {
        let radius_v = radius_v.max(1);
        self.cfg.radius_v = radius_v;
        self.loader.radius_v = radius_v;
        self.refresh_load_offsets();
        self.load_cursor = 0;
        self.planned_at = ChunkPos::new(Coord::MIN, 0, 0);
    }

    /// 玩家换了区块后，步长变了的区块重新网格化。
    pub(super) fn retier(&mut self) {
        if self.center == self.tiered_at {
            return;
        }
        self.tiered_at = self.center;
        self.retier_finishes();
        if self.cfg.lod.is_empty() {
            return;
        }
        let stale: Vec<(ChunkPos, i32)> = self
            .mesh_step
            .iter()
            .map(|(p, s)| (*p, self.step_at(*p), *s))
            .filter(|(_, new, old)| new != old)
            .map(|(p, new, _)| (p, new))
            .collect();
        // 先把新步长都记下：近处的先重建，那时它要看得到远一点的邻居将变成什么样，
        // 按旧的算就会留下一面朝着邻居的多余侧面，或者漏掉该有的。
        self.mesh_step.extend(stale.iter().copied());
        // 粗细切换后，贴着它的细区块要重新网格化，边界面才会跟着变。
        let fine_next_to: Vec<ChunkPos> = stale
            .iter()
            .flat_map(|(p, _)| neighbours(*p))
            .filter(|n| self.mesh_step.get(n).copied() == Some(1))
            .collect();
        self.wanting_mesh.extend(stale.into_iter().map(|(p, _)| p));
        self.wanting_mesh.extend(fine_next_to);
    }

    /// `pos` 该用的合并步长，区块每次换步长都先记进 `mesh_step`。
    pub(super) fn step_at(&self, pos: ChunkPos) -> i32 {
        let current = self.mesh_step.get(&pos).copied().unwrap_or(1);
        step_for(&self.cfg.lod, self.detail_center(pos), pos, current)
    }

    /// 邻接的区块里用粗网格的那些。还没建网格的按它将用的算，并且记下来：
    /// 玩家在它建好之前走开，步长变了，[`Self::retier`] 才知道这里也要跟着重建。
    /// 空区块没有网格，不算。
    pub(super) fn coarse_around(&mut self, pos: ChunkPos) -> HashSet<ChunkPos> {
        let solid = |p: &ChunkPos| self.world.chunk(*p).is_some_and(|c| !c.is_empty());
        let steps: Vec<_> = neighbours(pos)
            .filter(solid)
            .map(|p| (p, self.step_at(p)))
            .collect();
        self.mesh_step.extend(steps.iter().copied());
        steps
            .into_iter()
            .filter(|(_, step)| *step > 1)
            .map(|(p, _)| p)
            .collect()
    }
}
