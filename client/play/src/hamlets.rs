//! 自然小村在单机宿主里的接线：生成器接上小村，玩家走近时让村民住进去。
//!
//! 选址与布局在 `mw-hamlet`。每座村子只住一次，记在村庄存档里。

use crate::game::VoxelGame;
use mw_hamlet::{landmarks, residents, sites_in, Cell, BLOCKS};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Registry};
use mw_worldgen::terrain::LayeredTerrain;
use mw_worldgen::WorldGen;

/// 玩家离村子这么近（格）时让村民住进去。
const NEAR: i64 = 48;
/// 查一次的间隔（游戏毫秒）。
const EVERY_MS: u64 = 1_000;

/// 默认预设的生成器接上遗迹和小村。
pub(crate) fn dress(gen: WorldGen, preset: &str, registry: &Registry) -> WorldGen {
    let gen = mw_ruins::dress_home(gen, preset);
    mw_hamlet::dress(gen, preset, |n| registry.lookup(n))
}

impl VoxelGame {
    pub(crate) fn found_hamlets(&mut self) {
        let now = self.actor_sim_ms();
        if now < self.utility.hamlet_check_ms {
            return;
        }
        self.utility.hamlet_check_ms = now + EVERY_MS;
        let p = self.player.body.pos;
        let (x, z) = (p.x.floor() as i64, p.z.floor() as i64);
        let terrain = LayeredTerrain::default();
        let near = sites_in(
            self.seed(),
            &terrain,
            [x - NEAR, z - NEAR],
            [x + NEAR, z + NEAR],
        );
        for site in near {
            if self.dim.village.is_founded(site.cell) {
                continue;
            }
            // 井对得上才算这里真的生成过村子：别的世界类型和还没装载的区块都对不上。
            let built = landmarks(&site).into_iter().all(|([x, y, z], cell)| {
                let at = BlockPos::new(x as i32, y as i32, z as i32);
                let want = self.registry.lookup(BLOCKS[cell as usize]);
                cell != Cell::Air && self.dim.streamer.world().block(at) == want
            });
            if !built {
                continue;
            }
            let mut moved_in = false;
            for [x, y, z] in residents(&site) {
                let at = BlockPos::new(x as i32, y as i32, z as i32);
                moved_in |= self.invite_villager(at).is_some();
            }
            if moved_in {
                self.dim.village.found(site.cell);
            }
        }
    }
}
