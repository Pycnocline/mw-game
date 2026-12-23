//! 服务端的漏斗、合成器与对接口推进：规则在 `mw_mod_containers`，这里按游戏时间顺序
//! 补算邻近熔炉、取差量、写交接日志再提交。

use super::handoff::Ledger;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_fleet::{pocketed, Mouth, Trade};
use mw_mod_containers::crafter::CRAFTER_SLOTS;
use mw_mod_containers::dock::{dock, DOCK_SLOTS};
use mw_mod_containers::hopper::{craft_stage, hopper_stage, HOPPER_PERIOD_MS, HOPPER_SLOTS};
use mw_mod_containers::ContainersStage;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockPos, ChunkPos, LocalPos, CHUNK_SIZE};
use std::collections::BTreeMap;

/// 漏斗与合成器在日志里的写者编号。
const HOPPER_WRITER: u64 = crate::authority::writers::HOPPER;
/// 一刻最多补跑的周期数（一分钟）；停顿更久的部分不补。
const MAX_CATCH_UP: u64 = 60_000 / HOPPER_PERIOD_MS;

impl AuthorityState {
    /// 当前维度的漏斗和合成器推进到现在。
    pub(super) fn step_hoppers(&mut self) -> Result<()> {
        let slot = self.world.now_ms() / HOPPER_PERIOD_MS;
        let done = self.chests.sim.hopper_slot.replace(slot).unwrap_or(slot);
        let with = |n: usize| -> Vec<[i32; 3]> {
            let all = self.chests.containers.iter();
            all.filter(|(_, c)| c.slots().len() == n)
                .map(|(p, _)| *p)
                .collect()
        };
        // (时刻, 合成器位置；搬运为空)：同一时刻先搬运后合成。
        let mut due: Vec<(u64, Option<[i32; 3]>)> = Vec::new();
        let rises = self.circuit.rises();
        if !rises.is_empty() {
            let crafters = with(CRAFTER_SLOTS);
            due.extend(
                rises
                    .into_iter()
                    .filter(|(_, p)| crafters.contains(p))
                    .map(|(t, p)| (t, Some(p))),
            );
        }
        let hoppers = if done < slot {
            with(HOPPER_SLOTS)
        } else {
            Vec::new()
        };
        let docks = if done < slot {
            self.dock_goods(with(DOCK_SLOTS))?
        } else {
            Vec::new()
        };
        if !hoppers.is_empty() || !docks.is_empty() {
            let from = done.max(slot.saturating_sub(MAX_CATCH_UP));
            due.extend((from + 1..=slot).map(|k| (k * HOPPER_PERIOD_MS, None)));
        }
        if due.is_empty() {
            return Ok(());
        }
        due.sort_unstable();
        let stops: BTreeMap<_, _> = self.circuit.held_every(HOPPER_PERIOD_MS);
        for (at, crafter) in due {
            let near = crafter.map_or_else(|| hoppers.clone(), |p| vec![p]);
            for [x, y, z] in near {
                for near in [[x, y + 1, z], [x, y - 1, z], [x - 1, y, z], [x + 1, y, z]] {
                    self.chests.catch_up(near, at);
                }
                self.chests.catch_up([x, y, z - 1], at);
                self.chests.catch_up([x, y, z + 1], at);
            }
            let stage = self.automation_stage(at, crafter, &stops, &docks)?;
            let Some(part) = self.chest_part(&stage) else {
                continue;
            };
            let op = self.chests.rev() + 1;
            let who = (PlayerId(HOPPER_WRITER), OpId(op), at, Digest(0));
            self.log_parts(
                Ledger::Server,
                who,
                mw_journal::Handoff::None,
                vec![part],
                &[],
            )?;
            self.chests.commit(stage, at);
        }
        Ok(())
    }

    /// 一个时刻的差量：`crafter` 为空是全部漏斗搬运一次，否则是那台合成器做一份。
    fn automation_stage(
        &self,
        at: u64,
        crafter: Option<[i32; 3]>,
        stops: &BTreeMap<u64, std::collections::BTreeSet<[i32; 3]>>,
        docks: &[([i32; 3], [i32; 3])],
    ) -> Result<ContainersStage> {
        let names = self.block_names_near()?;
        let name = |at| names(at);
        let state = &self.chests.containers;
        Ok(match crafter {
            None => {
                let held = |pos| stops.get(&at).is_some_and(|s| s.contains(&pos));
                hopper_stage(state, name, held, docks)
            }
            Some(pos) => match self.chests.sim.recipes() {
                Some(recipes) => craft_stage(state, name, &[pos], recipes),
                None => ContainersStage::default(),
            },
        })
    }

    /// 地上或载具上某一格的方块名；区块没加载时没有。
    pub(super) fn block_names_near<'a>(
        &'a self,
    ) -> Result<impl Fn([i32; 3]) -> Option<&'a str> + 'a> {
        let snap = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?
            .1;
        let names = &self.block_names;
        Ok(move |[x, y, z]: [i32; 3]| {
            let chunk = ChunkPos::new(
                x.div_euclid(CHUNK_SIZE),
                y.div_euclid(CHUNK_SIZE),
                z.div_euclid(CHUNK_SIZE),
            );
            let local = LocalPos::new(
                x.rem_euclid(CHUNK_SIZE) as u8,
                y.rem_euclid(CHUNK_SIZE) as u8,
                z.rem_euclid(CHUNK_SIZE) as u8,
            );
            // 载具上的漏斗和箱子记在口袋坐标，地形里没有。
            let ground = snap.chunks.get(&chunk).map(|c| c.get(local));
            let id = ground.or_else(|| {
                let at = [x, y, z];
                let (_, cell) = self.decks.pocket_cell(at)?;
                Some(self.decks.pocket_space(at)?.get(cell))
            })?;
            names.get(id.0 as usize).map(String::as_str)
        })
    }

    /// 重新看一遍哪些对接口对上了，顺便记下来给司机看。
    fn dock_goods(&mut self, ports: Vec<[i32; 3]>) -> Result<Vec<([i32; 3], [i32; 3])>> {
        let goods = self.docked(ports)?;
        if let Some(yard) = self.decks.yard.as_mut() {
            yard.docked.goods.clone_from(&goods);
        }
        let raw = |p: BlockPos| [p.x, p.y, p.z];
        Ok(goods.into_iter().map(|(a, b)| (raw(a), raw(b))).collect())
    }

    /// 此刻对上的对接口。`ports` 是 [`DOCK_SLOTS`] 格的容器，里面有别的箱子，按方块名认。
    fn docked(&self, ports: Vec<[i32; 3]>) -> Result<Vec<(BlockPos, BlockPos)>> {
        let Some(yard) = self.decks.yard.as_ref().filter(|_| !ports.is_empty()) else {
            return Ok(Vec::new());
        };
        let name = self.block_names_near()?;
        let mouth = |at: [i32; 3]| {
            let d = dock(name(at)?)?;
            let toward = d.toward;
            let trade = if d.sends { Trade::Sends } else { Trade::Takes };
            Some(Mouth { toward, trade })
        };
        let aboard = ports.into_iter().filter_map(|at| {
            let (key, cell) = pocketed(BlockPos::new(at[0], at[1], at[2]))?;
            Some((key, cell, mouth(at)?))
        });
        let links = yard.fleet.docked(aboard, |p| mouth([p.x, p.y, p.z]));
        Ok(links.goods)
    }
}
