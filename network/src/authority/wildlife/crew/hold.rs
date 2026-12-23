//! 把还有活的区块留在内存里：不被淘汰，重启后重新装上。挑法与单机同一份。

use crate::authority::state::AuthorityState;
use mw_crew::{depot_cells, pick_held};
use mw_world::{BlockPos, ChunkPos};
use std::collections::HashSet;

/// 多久重新挑一次，毫秒游戏时间。
const EVERY_MS: u32 = 500;
/// 一个维度里全部工程队合起来最多留住的区块数。
const MAX_DIM_HELD: usize = 4 * mw_crew::MAX_HELD;

#[derive(Default)]
pub(super) struct Held {
    pub(super) chunks: HashSet<ChunkPos>,
    left_ms: u32,
}

impl AuthorityState {
    /// 这个区块是不是正被某个工地留住。
    pub(in crate::authority) fn crew_holds(&self, pos: ChunkPos) -> bool {
        self.wildlife.crews.held.chunks.contains(&pos)
    }

    /// 为工地留住的区块数。
    pub(in crate::authority) fn crew_held_count(&self) -> usize {
        self.wildlife.crews.held.chunks.len()
    }

    /// 隔一会儿按没做完的工程重挑，没装上的装上。
    pub(super) fn hold_crew_sites(&mut self) -> anyhow::Result<()> {
        let ms = self.world.tick_ms();
        if let Some(left) = self.wildlife.crews.held.left_ms.checked_sub(ms) {
            if left > 0 {
                self.wildlife.crews.held.left_ms = left;
                return Ok(());
            }
        }
        let at = |[x, y, z]: [i32; 3]| BlockPos::new(x, y, z).chunk();
        let host = &self.wildlife.crews;
        let mut held = HashSet::new();
        for work in host.works.values() {
            let mut depots: Vec<[i32; 3]> = work.crew.home().into_iter().collect();
            let mut sites: Vec<ChunkPos> = work.crew.pending().iter().map(|t| at(t.pos)).collect();
            if let Some(build) = &work.build {
                depots.push(build.depot);
                sites.extend(build.upcoming().map(BlockPos::chunk));
            } else if let Some((depot, _)) = &work.saved {
                // 还没对上方块表的搭建，先把工程仓装上。
                depots.push(*depot);
                sites.push(at(*depot));
            }
            let near: Vec<ChunkPos> = depots.into_iter().flat_map(depot_cells).map(at).collect();
            held.extend(pick_held(&near, &sites, &host.held.chunks));
            if held.len() >= MAX_DIM_HELD {
                break;
            }
        }
        let missing: Vec<ChunkPos> = held
            .iter()
            .copied()
            .filter(|&c| !self.is_resident(c))
            .collect();
        self.wildlife.crews.held = Held {
            chunks: held,
            left_ms: EVERY_MS,
        };
        if !missing.is_empty() && self.has_chunk_loader() {
            self.ensure_resident_many(&missing, |_, _| {})?;
        }
        Ok(())
    }
}
