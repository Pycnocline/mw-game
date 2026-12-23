//! 服务端的物理宿主：流体、下落与支撑由 `mw-mod-physics` 独占，本文件只做接线。
//!
//! - 时间：模拟线程每个固定步长把世界毫秒时钟交给 [`PhysicsState::advance`]，
//!   流体每 50 ms、下落与支撑每 60 ms 一步，补算与预算上限见域包，结果与调度频率无关。
//! - 写格子：拟议的格子变化经 `land_bulk` 先落交接日志再一次提交（要么全成要么全不成），区块修订与发布、落盘与玩家编辑走同一条路径。
//! - 观察：玩家与管理命令改了区块（区块修订变了）时，与上次见到的内容逐格比对，
//!   只通知真变了的格子，跨区块边缘的邻格由域包处理；物理自己写的内容当场记下，不会自己触发自己。
//!   新装载的区块按单机的区块载入规则排队，卸载的区块丢弃其中的待查项。
//! - 存档：状态域 `base_physics`（存储域名不许冒号，载荷即 `base:physics` v1，与单机同名同字节），
//!   没有该域或读不出时按旧档方式从已装载区块重建，队列只是可重建的派生数据。
//! - 与单机不同：碎掉的方块不产生掉落物，也不处理木门另一半，掉落与门由地形与掉落域的负责方接入。

use super::physics_view::{Cells, PhysicsBlocks};
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::group;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_mod_environment::EnvironmentRead;
use mw_mod_physics::{decode_v1, encode_v1, FallMode, PhysicsState, Pos};
use mw_runtime::StateStore;
use mw_world::{snow_steps, snowfall, snowmelt, BlockId, Chunk, ChunkPos, LocalPos};
use mw_worldgen::water_tone::precipitation_at;
use std::collections::BTreeMap;
use std::sync::Arc;

/// 物理状态的存储域名，与单机宿主一致。
pub(super) const PHYSICS_DOMAIN: &str = "base_physics";

pub(super) struct PhysicsHost {
    state: PhysicsState,
    /// 没有物理存档：新装载的区块按坐标并入全部待查项。
    legacy: bool,
    blocks: Option<Arc<PhysicsBlocks>>,
    /// 上次见到的区块内容。
    seen: BTreeMap<ChunkPos, Chunk>,
    revs: BTreeMap<[i32; 3], u64>,
}

fn at(c: ChunkPos) -> Pos {
    [c.x, c.y, c.z]
}

impl PhysicsHost {
    pub(super) fn open(store: &mut dyn StateStore, now_ms: u64) -> Result<Self> {
        let mut host = Self {
            state: PhysicsState::at(now_ms),
            legacy: true,
            blocks: None,
            seen: BTreeMap::new(),
            revs: BTreeMap::new(),
        };
        if let Some(bytes) = store.read_state(PHYSICS_DOMAIN)? {
            match decode_v1(&bytes) {
                Ok(mut state) => {
                    state.skip_to(now_ms);
                    host.state = state;
                    host.legacy = false;
                }
                Err(e) => eprintln!("存档里的物理状态读不出：{e}，按旧档方式从已载入区块重建"),
            }
        }
        Ok(host)
    }

    pub(super) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        store.write_state(PHYSICS_DOMAIN, &encode_v1(&self.state))?;
        Ok(())
    }

    /// 吸收自上次以来的区块装卸与外部改动。
    fn observe(&mut self, view: &Cells, revs: &BTreeMap<[i32; 3], u64>) {
        let now = &view.terrain.chunks;
        if !self.seen.keys().eq(now.keys()) {
            self.observe_residency(view, revs);
        }
        let mut changed = Vec::new();
        for (&key, &rev) in revs {
            if self.revs.get(&key) == Some(&rev) {
                continue;
            }
            self.revs.insert(key, rev);
            let pos = ChunkPos::new(key[0], key[1], key[2]);
            let (Some(old), Some(chunk)) = (self.seen.get_mut(&pos), now.get(&pos)) else {
                continue;
            };
            let origin = pos.origin();
            old.differences(chunk, |i, _, _| {
                let p = LocalPos::from_index(i);
                changed.push([
                    origin.x + i32::from(p.x),
                    origin.y + i32::from(p.y),
                    origin.z + i32::from(p.z),
                ]);
            });
            old.clone_from(chunk);
        }
        if !changed.is_empty() {
            self.state.notify_changed_many(view, &changed);
        }
    }

    /// 区块装卸：卸载的丢弃待查项，新装载的按单机规则排队。
    fn observe_residency(&mut self, view: &Cells, revs: &BTreeMap<[i32; 3], u64>) {
        let now = &view.terrain.chunks;
        let gone: Vec<ChunkPos> = self
            .seen
            .keys()
            .filter(|c| !now.contains_key(c))
            .copied()
            .collect();
        let chunks: Vec<Pos> = gone.iter().map(|&c| at(c)).collect();
        self.state.forget_chunks(&chunks);
        for c in gone {
            self.seen.remove(&c);
        }
        for (&c, chunk) in now {
            if self.seen.contains_key(&c) {
                continue;
            }
            if self.legacy {
                self.state.adopt_chunks(view, &[at(c)]);
            } else {
                self.state.notify_chunk(view, at(c));
            }
            // 刚装载的内容就是比对的起点；多数区块不会再改，收拢着放。
            let mut chunk = chunk.clone();
            chunk.condense();
            self.seen.insert(c, chunk);
            if let Some(&rev) = revs.get(&at(c)) {
                self.revs.insert(at(c), rev);
            }
        }
    }
}

impl AuthorityState {
    /// 存档方块表上的方块规则，首次用到时建，物理与爆炸共用。
    pub(in crate::authority) fn physics_blocks(&mut self) -> Result<Arc<PhysicsBlocks>> {
        let slot = &mut self.wildlife.physics.blocks;
        if let Some(blocks) = slot {
            return Ok(blocks.clone());
        }
        let built = Arc::new(PhysicsBlocks::build(&self.block_names)?);
        Ok(slot.insert(built).clone())
    }

    /// 爆炸刚写下这些空格：挨着大水体的缺口稍后灌满，见 `PhysicsState::flood_after_blast`。
    pub(in crate::authority) fn flood_crater(&mut self, air: &[(Pos, BlockId)]) -> Result<()> {
        let blocks = self.physics_blocks()?;
        let (_, terrain) = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?;
        let view = Cells {
            terrain,
            blocks: &blocks,
        };
        let removed: Vec<Pos> = air.iter().map(|&(p, _)| p).collect();
        let ceiling = mw_worldgen::terrain::SEA_LEVEL as i32;
        self.wildlife
            .physics
            .state
            .flood_after_blast(&view, &removed, ceiling);
        Ok(())
    }

    /// 把物理推进到世界时钟，拟议的格子变化经地形命令提交。
    pub(in crate::authority) fn step_physics(&mut self) -> Result<()> {
        let now = self.world.now_ms();
        let blocks = self.physics_blocks()?;
        let weather = mw_world::environment::WeatherRegistry::new();
        let snowing = self.wildlife.environment().view(&weather).precipitation > 0;
        let outdoors = self.cur_dim.is_main();
        let seed = self.wildlife.env.seed();
        let host = &mut self.wildlife.physics;
        let steps = snow_steps(host.state.now_ms(), now);
        let proposed = {
            let (_, terrain) = self
                .world
                .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
                .context("missing terrain snapshot")?;
            let view = Cells {
                terrain,
                blocks: &blocks,
            };
            host.observe(&view, &self.chunk_revs);
            let mut proposed = host.state.advance(&view, now);
            if outdoors {
                let chunks = || terrain.chunks.keys().copied();
                let kind = |x: i32, z: i32| precipitation_at(seed as i64, x.into(), z.into());
                let fallen: BTreeMap<Pos, BlockId> = steps
                    .flat_map(|step| {
                        if snowing {
                            snowfall(&view, &*blocks, seed, step, chunks(), kind)
                        } else {
                            snowmelt(&view, &*blocks, seed, step, chunks())
                        }
                    })
                    .map(|(p, b)| ([p.x, p.y, p.z], b))
                    .collect();
                proposed.sets.extend(fallen);
            }
            proposed
        };
        if proposed.sets.is_empty() && proposed.loose.is_empty() {
            return Ok(());
        }
        if !proposed.sets.is_empty() {
            let edits = group(&proposed.sets);
            // 与单机一致：地形拒绝写入（区块恰在此刻被淘汰）时丢弃这一批，队列由后续区块事件重建。
            if !self.land_bulk(&edits)? {
                let back: Vec<Pos> = proposed.loose.iter().flatten().map(|&(p, _)| p).collect();
                self.wildlife.fall_in_grid(&back);
                return Ok(());
            }
            for (pos, cells) in edits {
                let key = at(pos);
                let rev = self.chunk_revs.get(&key).copied().unwrap_or(0);
                self.wildlife.physics.revs.insert(key, rev);
                if let Some(seen) = self.wildlife.physics.seen.get_mut(&pos) {
                    cells.into_iter().for_each(|(p, id)| {
                        seen.set(p, id);
                    });
                }
            }
            self.spawn_leaf_decay_drops(&proposed.decayed, &proposed.broke)?;
        }
        self.launch_loose(proposed.loose)
    }

    /// 自然枯萎的树叶按坐标只结算一次树苗概率掉落；剪刀专属植物失去支撑时只给常规与概率产物。
    /// 经 `writers::LEAVES` 与 `land_spoil_as` 入交接日志并核对容量，避免与 `player: 0` 冲突。
    fn spawn_leaf_decay_drops(
        &mut self,
        decayed: &[(Pos, BlockId)],
        broke: &[(Pos, BlockId)],
    ) -> Result<()> {
        if decayed.is_empty() && broke.is_empty() {
            return Ok(());
        }
        if self.world.revision(mw_mod_drops::DROPS_ID).is_none() {
            return Ok(());
        }
        let mut to_spawn: Vec<(Pos, &'static str)> = Vec::new();
        {
            let items = self.players.registry();
            for &(p, block) in decayed {
                if let Some(name) = self.block_names.get(block.0 as usize) {
                    if let Some(sapling) = mw_sandbox::mapping::bonus_drop(items, name, p) {
                        to_spawn.push((p, sapling));
                    }
                }
            }
            for &(p, block) in broke {
                if let Some(name) = self.block_names.get(block.0 as usize) {
                    if mw_sandbox::mapping::is_shears_harvest(name) {
                        if let Some(base) = mw_sandbox::mapping::clear_drop(items, name) {
                            to_spawn.push((p, base));
                        }
                        if let Some(bonus) = mw_sandbox::mapping::bonus_drop(items, name, p) {
                            to_spawn.push((p, bonus));
                        }
                    }
                }
            }
        }
        for (p, key) in to_spawn {
            let Some(item) = crate::authority::death_scatter::table_index(
                self,
                &mw_runtime::action::ResKey::plain(key),
            ) else {
                continue;
            };
            self.land_spoil_as(crate::authority::writers::LEAVES, p, (item, 1))?;
        }
        Ok(())
    }
}

impl super::Wildlife {
    /// 世界种子，查地区降水用。
    pub(in crate::authority) fn seed(&self) -> u64 {
        self.env.seed()
    }

    /// 设置重力方块下落模式，见 [`PhysicsState::set_fall_mode`]。
    pub(in crate::authority) fn set_fall_mode(&mut self, mode: FallMode) {
        self.physics.state.set_fall_mode(mode);
    }

    /// 将这些重力方块退回逐格下落兜底。
    pub(in crate::authority) fn fall_in_grid(&mut self, positions: &[Pos]) {
        if !positions.is_empty() {
            self.physics.state.fall_in_grid(positions);
        }
    }
}
