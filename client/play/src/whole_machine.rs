//! 占好几格的整机对玩家来说是一台机器：点哪一格都算点主格，描边描整台，缺了一角就整台倒下。

use crate::game::VoxelGame;
use mw_player::{FrameOutput, UseAction};
use mw_world::body::{cells_of, home_of};
use mw_world::{BlockId, BlockPos, BlockRegistry, Body};
use std::collections::HashSet;

/// 格内的一个盒子，两角按 0..=1。
pub(crate) type CellBox = ([f32; 3], [f32; 3]);

/// 不超过这么多格的整机逐格描边。
const EACH: usize = 60;

impl VoxelGame {
    /// 右键点在整机的占位格上时，当作点了主格；点在压板线的部件上，当作点了主机架。
    pub(crate) fn aim_at_home(&self, out: &mut FrameOutput) {
        if let Some(UseAction::Use(cell)) = &mut out.action {
            let home = self.machine_home(BlockPos::new(cell.x, cell.y, cell.z));
            let home = self.window_home(home);
            *cell = glam::IVec3::new(home.x, home.y, home.z);
        }
    }

    /// `at` 所属整机的主格；不是整机就原样返回。
    pub fn machine_home(&self, at: BlockPos) -> BlockPos {
        home_of(self.dim.streamer.world(), &*self.registry, at).map_or(at, |(home, _)| home)
    }

    /// 占好几格、材质包里却没有造型的机器有几种。只画得出主格那一格，其余的格子看不见；
    /// 程序和资源同一版时总是 0。
    pub fn undrawn_machines(&self) -> usize {
        let drawn: HashSet<&str> = self.models.rigs.blocks().map(|(name, ..)| name).collect();
        let ids = (0..self.registry.len() as u32).map(BlockId);
        ids.filter(|id| matches!(self.registry.body(*id), Some(Body::Home(c)) if !c.is_empty()))
            // 四个朝向算一种。
            .filter(|id| self.registry.state(*id).is_none_or(|s| s.index == 0))
            .filter_map(|id| self.registry.def(id))
            .filter(|def| !drawn.contains(def.name.as_str()))
            .count()
    }

    /// 是不是整机的占位格。
    pub(crate) fn is_fill(&self, block: BlockId) -> bool {
        matches!(self.registry.body(block), Some(Body::Fill(_)))
    }

    /// 整机各格的线框，坐标相对 `at` 那一格；单格方块返回 `None`。
    pub(crate) fn whole_outline(&self, at: BlockPos) -> Option<Vec<Vec<CellBox>>> {
        let (home, block) = home_of(self.dim.streamer.world(), &*self.registry, at)?;
        let cells: Vec<BlockPos> = cells_of(&*self.registry, home, block).collect();
        if cells.is_empty() {
            return None;
        }
        let from = |p: BlockPos| [p.x - at.x, p.y - at.y, p.z - at.z].map(|v| v as f32);
        if cells.len() > EACH {
            // 上百格的大件只描外框，逐格描又密又慢。
            let all = || std::iter::once(home).chain(cells.iter().copied()).map(from);
            let lo = std::array::from_fn(|i| all().map(|c| c[i]).fold(f32::MAX, f32::min));
            let hi = std::array::from_fn(|i| all().map(|c| c[i] + 1.).fold(f32::MIN, f32::max));
            return Some(vec![vec![(lo, hi)]]);
        }
        let boxes = std::iter::once(home).chain(cells).map(from);
        Some(vec![boxes.map(|lo| (lo, lo.map(|v| v + 1.))).collect()])
    }

    /// 在 `at` 放下 `block` 时，它要占的格子里有没有哪格碰到玩家。
    pub(crate) fn body_hits(
        &self,
        at: BlockPos,
        block: BlockId,
        overlap: impl Fn(BlockPos) -> bool,
    ) -> bool {
        cells_of(&*self.registry, at, block).any(overlap)
    }
}
