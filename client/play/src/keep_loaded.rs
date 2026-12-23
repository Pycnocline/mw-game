//! 人走开后工地照常施工：把还有活的区块留在内存里，有数量上限，可以关掉。

use crate::game::VoxelGame;
use mw_crew::{depot_cells, pick_held};
use mw_world::{BlockPos, ChunkPos};
use std::collections::HashSet;

/// 多久重新挑一次，毫秒游戏时间。
const EVERY_MS: u32 = 500;

impl VoxelGame {
    /// 走开后是否继续施工。
    pub fn keeps_sites(&self) -> bool {
        self.dim.works.keep
    }

    /// 打开或关掉“走开后继续施工”。
    pub fn set_keeps_sites(&mut self, keep: bool) {
        self.dim.works.keep = keep;
        self.dim.works.held_ms = 0;
    }

    /// 现在为工地留住的区块数。
    pub fn held_site_chunks(&self) -> usize {
        self.dim.works.held.len()
    }

    /// 每帧调用：隔一会儿按没做完的工程重新挑要留住的区块。
    pub(crate) fn hold_sites(&mut self, ms: u32) {
        if let Some(left) = self.dim.works.held_ms.checked_sub(ms) {
            if left > 0 {
                self.dim.works.held_ms = left;
                return;
            }
        }
        self.dim.works.held_ms = EVERY_MS;
        let held = self.pick_site_chunks();
        self.dim.streamer.set_hold(held.iter().copied());
        self.dim.works.held = held;
    }

    fn pick_site_chunks(&self) -> HashSet<ChunkPos> {
        let works = &self.dim.works;
        if !works.keep {
            return HashSet::new();
        }
        let at = |[x, y, z]: [i32; 3]| BlockPos::new(x, y, z).chunk();
        #[cfg_attr(not(feature = "factory"), allow(unused_mut))]
        let mut depots: Vec<[i32; 3]> = works.crew.home().into_iter().collect();
        #[cfg_attr(not(feature = "factory"), allow(unused_mut))]
        let mut sites: Vec<ChunkPos> = works.crew.pending().iter().map(|t| at(t.pos)).collect();
        #[cfg(feature = "factory")]
        if let Some(mega) = &works.mega {
            depots.extend(mega.depot);
            sites.extend(mega.queue.upcoming(mega.job).map(BlockPos::chunk));
        }
        let near: Vec<ChunkPos> = depots.into_iter().flat_map(depot_cells).map(at).collect();
        pick_held(&near, &sites, &works.held)
    }
}
