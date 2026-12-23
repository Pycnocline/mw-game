//! 牧场在服务端的世界读写：区块取自地形快照，生物经生物宿主，产出不落地。

use crate::authority::terrain::TerrainSnapshot;
use crate::authority::wildlife::Wildlife;
use mw_mod_husbandry::host::{Cell, PastureHost, PenPos, Stray};
use mw_world::{BlockPos, ChunkPos, AIR};

fn loaded(terrain: &TerrainSnapshot, pos: PenPos) -> bool {
    let chunk: ChunkPos = BlockPos::new(pos[0], pos[1], pos[2]).chunk();
    terrain.chunks.contains_key(&chunk)
}

/// 世界种子与草地方块在存档方块表里的编号。
#[derive(Clone, Copy)]
pub(super) struct Land {
    pub seed: u64,
    pub grass: Option<u32>,
}

fn cell(terrain: &TerrainSnapshot, grass: Option<u32>, pos: PenPos) -> Option<Cell> {
    let at = BlockPos::new(pos[0], pos[1], pos[2]);
    let block = terrain.chunks.get(&at.chunk())?.get(at.local());
    Some(match block {
        AIR => Cell::Open,
        b if Some(b.0) == grass => Cell::Grass,
        _ => Cell::Other,
    })
}

/// 推进用的宿主：生物读写落到 [`Wildlife`]；畜栏产出暂存，散养掉落收集后由推进步骤写入掉落域。
pub(super) struct ServerPasture<'a> {
    pub terrain: &'a TerrainSnapshot,
    pub wildlife: &'a mut Wildlife,
    pub land: Land,
    pub pending_drops: Vec<(PenPos, String, u32)>,
}

impl PastureHost for ServerPasture<'_> {
    fn loaded(&self, pos: PenPos) -> bool {
        loaded(self.terrain, pos)
    }
    fn seed(&self) -> u64 {
        self.land.seed
    }
    fn cell(&self, pos: PenPos) -> Option<Cell> {
        cell(self.terrain, self.land.grass, pos)
    }
    fn strays(&self) -> Vec<Stray> {
        self.wildlife
            .active_actors()
            .into_iter()
            .map(|(id, species, pos_mm)| Stray {
                id,
                species,
                pos_mm,
            })
            .collect()
    }
    fn spawn(&mut self, species: &str, pos_mm: [i32; 3]) -> Option<u64> {
        self.wildlife.spawn_kind(species, pos_mm)
    }
    fn drop_item(&mut self, pos: PenPos, item: &str, count: u32) {
        if count > 0 {
            self.pending_drops.push((pos, item.to_owned(), count));
        }
    }
    fn auto_collect(&self) -> bool {
        false
    }
}

/// 核对阶段用的宿主：只在草稿上算，不碰生物。若这一步需要生成生物，记下来让命令被拒，
/// 等下一刻的推进先结算，避免草稿被丢弃后生物已经出生。
pub(super) struct PlanPasture<'a> {
    pub terrain: &'a TerrainSnapshot,
    pub wanted_spawn: bool,
    pub land: Land,
}

impl PastureHost for PlanPasture<'_> {
    fn loaded(&self, pos: PenPos) -> bool {
        loaded(self.terrain, pos)
    }
    fn seed(&self) -> u64 {
        self.land.seed
    }
    fn cell(&self, pos: PenPos) -> Option<Cell> {
        cell(self.terrain, self.land.grass, pos)
    }
    fn strays(&self) -> Vec<Stray> {
        Vec::new()
    }
    fn spawn(&mut self, _: &str, _: [i32; 3]) -> Option<u64> {
        self.wanted_spawn = true;
        None
    }
    fn drop_item(&mut self, _: PenPos, _: &str, _: u32) {}
    fn auto_collect(&self) -> bool {
        false
    }
}
