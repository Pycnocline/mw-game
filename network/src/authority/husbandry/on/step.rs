//! 模拟线程每刻推进牧场：吸收区块装入，把活动生物绑定到畜栏，按世界毫秒时钟结算产出与出生。

use super::world::ServerPasture;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_runtime::local::Interval;
use mw_world::{ChunkPos, WorldEvent};
use std::collections::BTreeSet;

impl AuthorityState {
    /// 把畜牧推进到世界时钟。没有畜栏或没有接线时什么都不做。
    pub(in crate::authority) fn step_husbandry(&mut self) -> Result<()> {
        let now = self.world.now_ms();
        let Some(pens) = self.husbandry.as_mut() else {
            return Ok(());
        };
        if pens.host.is_empty() {
            pens.last_ms = now;
            return Ok(());
        }
        let (_, snap) = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain unavailable")?;
        let present: BTreeSet<ChunkPos> = snap.chunks.keys().copied().collect();
        let events: Vec<WorldEvent> = present
            .difference(&pens.seen)
            .map(|&c| WorldEvent::ChunkLoaded(c))
            .collect();
        pens.seen = present;
        let time = Interval {
            from: pens.last_ms,
            to: now.max(pens.last_ms),
        };
        let mut world = ServerPasture {
            terrain: snap,
            wildlife: &mut self.wildlife,
        };
        pens.host.step(time.to, &events, time, &mut world);
        pens.last_ms = time.to;
        Ok(())
    }
}
