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

/// 默认预设接入遗迹和小村；`"frontier"` 预设接入两阶段站点生成，不挂小村和旧遗迹。
pub(crate) fn dress(gen: WorldGen, preset: &str, registry: &Registry) -> WorldGen {
    if preset == mw_sites::FRONTIER_PRESET {
        return mw_sites::dress_frontier(gen, preset, |n| registry.lookup(n));
    }
    let gen = mw_ruins::dress_home(gen, preset);
    mw_hamlet::dress(gen, preset, |n| registry.lookup(n))
}

/// 仅在 `"frontier"` 预设下查询小屋宝箱的确定性战利品；默认预设返回空列表。
#[allow(dead_code)]
pub(crate) fn frontier_hut_loot(
    preset: &str,
    seed: i64,
    site_id: u64,
    chest_tag: u16,
) -> Vec<mw_sites::LootEntry> {
    if preset == mw_sites::FRONTIER_PRESET {
        mw_sites::hut_chest_loot(seed, mw_sites::SITE_VERSION, site_id, chest_tag)
    } else {
        Vec::new()
    }
}

/// 仅在 `"frontier"` 预设下查询高塔宝箱的确定性战利品；默认预设返回空列表。
#[allow(dead_code)]
pub(crate) fn frontier_tower_loot(
    preset: &str,
    seed: i64,
    site_id: u64,
    chest_tag: u16,
) -> Vec<mw_sites::LootEntry> {
    if preset == mw_sites::FRONTIER_PRESET {
        mw_sites::tower_chest_loot(seed, mw_sites::SITE_VERSION, site_id, chest_tag)
    } else {
        Vec::new()
    }
}

impl VoxelGame {
    pub(crate) fn found_hamlets(&mut self) {
        let now = self.actor_sim_ms();
        if now < self.utility.hamlet_check_ms {
            return;
        }
        self.utility.hamlet_check_ms = now + EVERY_MS;
        if self.generator.preset == mw_sites::FRONTIER_PRESET {
            crate::frontier_villages::found_frontier_villages(self);
            return;
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{BlockDef, ChunkPos};
    use mw_worldgen::versioning::DEFAULT_PRESET;
    use mw_worldgen::{digest, restore_world, Palette};

    fn test_registry() -> (Registry, Palette) {
        let mut reg = Registry::new();
        let palette = Palette::register(&mut reg).unwrap();
        for name in mw_sites::EXTRA_BLOCKS
            .iter()
            .copied()
            .chain(mw_hamlet::BLOCKS.into_iter().skip(1))
        {
            if reg.lookup(name).is_none() {
                reg.register(BlockDef::solid(name, 1)).unwrap();
            }
        }
        (reg, palette)
    }

    fn site_chunk_digest(gen: &WorldGen, pos: ChunkPos) -> u64 {
        digest(&gen.chunk(pos))
    }

    #[test]
    fn frontier_stage_order_and_standard_unchanged() {
        let (reg, palette) = test_registry();
        let std_gen = dress(
            restore_world(2026, palette.clone(), Vec::new()),
            DEFAULT_PRESET,
            &reg,
        );
        let std_names = std_gen.stage_names();
        assert!(!std_names.contains(&"sites"));
        assert!(std_names.contains(&"hamlets"));

        let fr_gen = dress(
            restore_world(2026, palette, Vec::new()),
            mw_sites::FRONTIER_PRESET,
            &reg,
        );
        let fr_names = fr_gen.stage_names();
        let spec = fr_names.iter().position(|&n| n == "specialty").unwrap();
        let sites = fr_names.iter().position(|&n| n == "sites").unwrap();
        let sup = fr_names.iter().position(|&n| n == "support").unwrap();
        assert_eq!(sites, spec + 1);
        assert_eq!(sup, sites + 1);
        assert!(!fr_names.contains(&"hamlets"));

        // 双端共享的实测站点区块（seed=2026）；锁定 standard 与 frontier 摘要以验证一致性与生效性。
        let probe = ChunkPos::new(-62, 4, 42);
        let std_digest = site_chunk_digest(&std_gen, probe);
        let fr_digest = site_chunk_digest(&fr_gen, probe);
        assert_eq!(std_digest, 0x6f06_2f1d_8bb5_cf40);
        assert_eq!(fr_digest, 0x93e2_6271_4469_536b);
        assert_ne!(std_digest, fr_digest);
    }
}
