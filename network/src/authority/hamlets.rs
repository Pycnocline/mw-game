//! 自然小村在服务端的接线：玩家走近时让村民住进去。选址与布局在 `mw-hamlet`。
//!
//! 住进去不记日志，随边界存档落盘；所以这里不动村庄的修订号（那是给日志重放用的）。

use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::dimension::DimensionId;
use anyhow::Result;
use mw_hamlet::{landmarks, residents, sites_in, Site, BLOCKS};
use mw_world::BlockPos;
use mw_worldgen::terrain::LayeredTerrain;

/// 玩家离村子这么近（格）时让村民住进去。
const NEAR: i64 = 48;
/// 查一次的间隔（游戏毫秒）。
const EVERY_MS: u64 = 1_000;

/// 井对得上才算这里真的生成过村子：别的世界类型和没装载的区块都对不上。
fn built(st: &AuthorityState, site: &Site) -> bool {
    let Some((_, terrain)) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) else {
        return false;
    };
    landmarks(site).into_iter().all(|([x, y, z], cell)| {
        let p = BlockPos::new(x as i32, y as i32, z as i32);
        terrain.chunks.get(&p.chunk()).is_some_and(|chunk| {
            st.block_names
                .get(chunk.get(p.local()).0 as usize)
                .is_some_and(|n| n == BLOCKS[cell as usize])
        })
    })
}

impl AuthorityState {
    pub(super) fn step_hamlets(&mut self) -> Result<()> {
        let now = self.world.now_ms();
        if self.cur_dim != DimensionId::main() || now < self.wildlife.village.checked_ms {
            return Ok(());
        }
        self.wildlife.village.checked_ms = now + EVERY_MS;
        if self.world_info.2 == mw_sites::FRONTIER_PRESET {
            return super::frontier_villages::step_frontier_villages(self);
        }
        let seed = self.angling.dim_seed(&self.cur_dim);
        let terrain = LayeredTerrain::default();
        for (_, feet) in self.online_positions() {
            let (x, z) = (feet[0].floor() as i64, feet[2].floor() as i64);
            let (min, max) = ([x - NEAR, z - NEAR], [x + NEAR, z + NEAR]);
            for site in sites_in(seed, &terrain, min, max) {
                if self.wildlife.village.state.is_founded(site.cell) || !built(self, &site) {
                    continue;
                }
                let mut moved_in = false;
                for home in residents(&site) {
                    let mm = [home[0] * 1000 + 500, home[1] * 1000, home[2] * 1000 + 500]
                        .map(|v| v as i32);
                    // 村子所在区块还没进生物活动范围时这次请不来，下次再试。
                    if let Ok(id) = self.wildlife.spawn_villager(mm) {
                        let home = home.map(|v| v as i32);
                        self.wildlife.village.state.settle(id, home);
                        moved_in = true;
                    }
                }
                if moved_in {
                    self.wildlife.village.state.found(site.cell);
                }
            }
        }
        Ok(())
    }
}
