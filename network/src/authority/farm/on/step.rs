//! 模拟线程每刻推进农耕：吸收区块装卸与外部改动，结算后把变化的作物阶段写回地形。

use super::grid::ServerGrid;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_mod_farm::host::{
    crop_stage_of, grow_edits_varied, has_water_within, is_sapling_block, rain_window,
    stage_block_name, Env,
};
use mw_runtime::local::Interval;
use mw_runtime::RawCmd;
use mw_world::{BlockPos, ChunkPos, Precipitation, WorldEvent, CHUNK_SIZE};
use mw_worldgen::water_tone::precipitation_at;
use std::collections::BTreeSet;

/// 农耕写地形用的写者编号，不与玩家、管理命令和物理的写者相撞。
const WRITER: u64 = crate::authority::writers::FARM;

fn chunk_of(pos: [i32; 3]) -> ChunkPos {
    let [x, y, z] = pos.map(|v| v.div_euclid(CHUNK_SIZE));
    ChunkPos::new(x, y, z)
}

fn is_raining_at(env: Env<'_>, pos: BlockPos, now: u64) -> bool {
    let kind = precipitation_at(env.seed, i64::from(pos.x), i64::from(pos.z));
    if kind.at_height(pos.y) != Precipitation::Rain {
        return false;
    }
    rain_window(env.weather, env.seed, env.view, now).0
}

impl AuthorityState {
    /// 把农耕推进到世界时钟。没有农田或没有接线时什么都不做。
    pub(in crate::authority) fn step_farm(&mut self) -> Result<()> {
        let now = self.world.now_ms();
        let sim = self.sim_range();
        let Some(farm) = self.farm.as_mut() else {
            return Ok(());
        };
        if farm.host.is_empty() {
            farm.last_ms = now;
            return Ok(());
        }
        let (_, snap) = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain unavailable")?;
        // 新装入的块和被外部改过的块，灌溉范围都可能变了。
        let present: BTreeSet<ChunkPos> = snap.chunks.keys().copied().collect();
        let mut events: Vec<WorldEvent> = present
            .difference(&farm.seen)
            .map(|&c| WorldEvent::ChunkLoaded(c))
            .collect();
        for (key, rev) in &self.chunk_revs {
            let pos = ChunkPos::new(key[0], key[1], key[2]);
            if farm.revs.get(key) != Some(rev) && present.contains(&pos) && farm.seen.contains(&pos)
            {
                events.push(WorldEvent::ChunkLoaded(pos));
            }
        }
        farm.revs.clone_from(&self.chunk_revs);
        farm.seen = present;
        let (host, water, opaque, emission) =
            (&mut farm.host, &farm.water, &farm.opaque, &farm.emission);
        let grid = ServerGrid {
            terrain: snap,
            water,
            opaque,
            emission,
        };
        let view = self.wildlife.environment().view(&farm.weather);
        let env = Env {
            seed: farm.seed,
            weather: &farm.weather,
            view: &view,
        };
        let time = Interval {
            from: farm.last_ms,
            to: now.max(farm.last_ms),
        };
        let env_seed = farm.seed;
        let stepped = host.step_in(&grid, env, &events, time, &|c| {
            sim.as_ref().is_none_or(|range| range.contains(c))
        });
        farm.last_ms = time.to;
        // 只改仍是作物方块且阶段不同的格子，作物被别的方块替换后迟到的阶段不能盖掉它。
        let mut edits = Vec::new();
        for (root, stage) in stepped.sync {
            let above = [root.x, root.y + 1, root.z];
            let Some(name) = super::plan::block_name_in(snap, &self.block_names, above) else {
                continue;
            };
            if crop_stage_of(&name).is_some_and(|c| c != stage) {
                if let Some(next) = stage_block_name(&name, stage) {
                    edits.push((above, next.to_owned()));
                }
            }
        }
        let now = time.to;
        let name_at =
            |p: BlockPos| super::plan::block_name_in(snap, &self.block_names, [p.x, p.y, p.z]);
        for (pos, salt) in stepped.grow {
            let Some(name) = name_at(pos).filter(|n| is_sapling_block(n)) else {
                continue;
            };
            match grow_edits_varied(env_seed, salt, pos, &name, &name_at) {
                Some(tree) => edits.extend(
                    tree.into_iter()
                        .map(|(p, block)| ([p.x, p.y, p.z], block.to_owned())),
                ),
                None => host.defer_sapling(pos, now, env_seed, salt),
            }
        }
        for pos in stepped.wild_grow {
            let wet = is_raining_at(env, pos, now)
                || has_water_within(&grid, pos, 1)
                || has_water_within(&grid, pos.offset([0, -1, 0]), 1);
            if let Some((at, block)) = host.wild_step(pos, now, env_seed, wet, &name_at) {
                edits.push(([at.x, at.y, at.z], block.to_owned()));
            }
        }
        self.farm_write(&edits)
    }

    /// 经地形 `place` 命令一次提交若干格，随后标脏区块，与玩家编辑同一条发布与落盘路径。
    pub(in crate::authority) fn farm_write(&mut self, edits: &[([i32; 3], String)]) -> Result<()> {
        if edits.is_empty() {
            return Ok(());
        }
        let Some(farm) = self.farm.as_mut() else {
            return Ok(());
        };
        let lines = edits
            .iter()
            .map(|(p, name)| format!("place {} {} {} {name}", p[0], p[1], p[2]))
            .collect::<Vec<_>>();
        let op = self.world.now_ms().max(farm.last_op + 1);
        let expected_revision = self.world.revision(TERRAIN_ID).unwrap_or(0);
        if let Err(e) = self.world.submit(RawCmd {
            target: TERRAIN_ID.into(),
            player: WRITER,
            op,
            expected_revision,
            payload: lines.join("\n").into_bytes(),
        }) {
            eprintln!("farm write rejected: {e:?}");
            return Ok(());
        }
        farm.last_op = op;
        let touched: BTreeSet<ChunkPos> = edits.iter().map(|(p, _)| chunk_of(*p)).collect();
        for pos in touched {
            self.mark_chunk_dirty(pos);
            let key = [pos.x, pos.y, pos.z];
            let rev = self.chunk_revs.get(&key).copied().unwrap_or(0);
            if let Some(farm) = self.farm.as_mut() {
                farm.revs.insert(key, rev);
            }
        }
        Ok(())
    }
}
