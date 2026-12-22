//! 人走开后工地照常施工：把还有活的区块留在内存里，有数量上限，可以关掉。

use crate::game::VoxelGame;
use mw_world::{BlockPos, ChunkPos};
use std::collections::HashSet;

/// 最多为工地留住的区块数。超出的部分等前面的做完再轮到。
pub const MAX_SITE_CHUNKS: usize = 96;
/// 工程仓周围取料的范围，格：附近的箱子和库网终端都在里面。
const DEPOT_SPAN: i32 = 8;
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
        if sites.is_empty() {
            return HashSet::new();
        }
        let mut near = Vec::new();
        for [x, y, z] in depots {
            for dx in [-DEPOT_SPAN, 0, DEPOT_SPAN] {
                for dy in [-DEPOT_SPAN, 0, DEPOT_SPAN] {
                    for dz in [-DEPOT_SPAN, 0, DEPOT_SPAN] {
                        near.push(at([x + dx, y + dy, z + dz]));
                    }
                }
            }
        }
        // 先工程仓周围，再保住上次已经留下且还有活的，最后按任务顺序补满：
        // 免得任务轮换时区块反复装卸。
        let wanted: HashSet<ChunkPos> = sites.iter().copied().collect();
        let kept = works.held.iter().filter(|c| wanted.contains(c));
        let mut held = HashSet::new();
        for &chunk in near.iter().chain(kept).chain(&sites) {
            if held.len() >= MAX_SITE_CHUNKS {
                break;
            }
            held.insert(chunk);
        }
        held
    }
}
