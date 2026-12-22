//! 服务端的漏斗推进：规则在 `mw_mod_containers::hopper`，这里按游戏时间的周期边界
//! 补算邻近熔炉、取差量、写交接日志再提交。

use super::handoff::Ledger;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_mod_containers::hopper::{hopper_stage, HOPPER_PERIOD_MS, HOPPER_SLOTS};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{ChunkPos, LocalPos, CHUNK_SIZE};
use std::collections::BTreeMap;

/// 漏斗搬运在日志里的写者编号。
const HOPPER_WRITER: u64 = crate::authority::writers::HOPPER;
/// 一刻最多补跑的周期数（一分钟）；停顿更久的部分不补。
const MAX_CATCH_UP: u64 = 60_000 / HOPPER_PERIOD_MS;

impl AuthorityState {
    /// 当前维度的漏斗推进到现在。
    pub(super) fn step_hoppers(&mut self) -> Result<()> {
        let slot = self.world.now_ms() / HOPPER_PERIOD_MS;
        let Some(done) = self.chests.sim.hopper_slot.replace(slot) else {
            return Ok(());
        };
        if done >= slot {
            return Ok(());
        }
        let hoppers: Vec<[i32; 3]> = self
            .chests
            .containers
            .iter()
            .filter(|(_, c)| c.slots().len() == HOPPER_SLOTS)
            .map(|(p, _)| *p)
            .collect();
        if hoppers.is_empty() {
            return Ok(());
        }
        let stops: BTreeMap<_, _> = self.circuit.held_every(HOPPER_PERIOD_MS);
        for k in done.max(slot.saturating_sub(MAX_CATCH_UP)) + 1..=slot {
            let at = k * HOPPER_PERIOD_MS;
            for &[x, y, z] in &hoppers {
                for near in [[x, y + 1, z], [x, y - 1, z], [x - 1, y, z], [x + 1, y, z]] {
                    self.chests.catch_up(near, at);
                }
                self.chests.catch_up([x, y, z - 1], at);
                self.chests.catch_up([x, y, z + 1], at);
            }
            let snap = self
                .world
                .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
                .context("missing terrain snapshot")?
                .1;
            let names = &self.block_names;
            let stage = hopper_stage(
                &self.chests.containers,
                |[x, y, z]| {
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
                    let id = snap.chunks.get(&chunk)?.get(local);
                    names.get(id.0 as usize).map(String::as_str)
                },
                |pos| stops.get(&at).is_some_and(|s| s.contains(&pos)),
            );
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
}
