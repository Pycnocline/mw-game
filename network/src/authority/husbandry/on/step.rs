//! 模拟线程每刻推进牧场：吸收区块装入，把活动生物绑定到畜栏，按世界毫秒时钟结算产出、出生与散养产蛋。

use super::world::ServerPasture;
use crate::authority::death_scatter::table_index;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::writers;
use anyhow::{Context, Result};
use mw_runtime::action::ResKey;
use mw_runtime::local::Interval;
use mw_world::WorldEvent;

impl AuthorityState {
    /// 把畜牧推进到世界时钟。新装载的区块里补放野生牲畜群；散养产蛋写入掉落域。没有接线时什么都不做。
    pub(in crate::authority) fn step_husbandry(&mut self) -> Result<()> {
        let now = self.world.now_ms();
        let sim = self.sim_range();
        let Some(pens) = self.husbandry.as_mut() else {
            return Ok(());
        };
        let (_, snap) = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain unavailable")?;
        let events: Vec<WorldEvent> = snap
            .chunks
            .keys()
            .filter(|c| !pens.seen.contains(c))
            .map(|&c| WorldEvent::ChunkLoaded(c))
            .collect();
        if !events.is_empty() || snap.chunks.len() != pens.seen.len() {
            pens.seen = snap.chunks.keys().copied().collect();
        }
        let time = Interval {
            from: pens.last_ms,
            to: now.max(pens.last_ms),
        };
        let mut world = ServerPasture {
            terrain: snap,
            wildlife: &mut self.wildlife,
            land: pens.land,
            pending_drops: Vec::new(),
        };
        pens.host.step_in(time.to, &events, time, &mut world, &|c| {
            sim.as_ref().is_none_or(|range| range.contains(c))
        });
        let drops = world.pending_drops;
        pens.last_ms = time.to;
        for (pos, item, count) in drops {
            if let Some(idx) = table_index(self, &ResKey::plain(item)) {
                self.land_spoil_as(writers::HUSBANDRY, pos, (idx, count))?;
            }
        }
        Ok(())
    }
}
