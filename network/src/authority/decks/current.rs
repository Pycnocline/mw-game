//! 载具用电：充电口对上就把车和站台的电网接通，电动机按操作杆取电。
//!
//! 规则在 `mw_fleet` 和 `mw_factory_host::Current`，与单机相同。电影响工厂做出多少东西，所以每次
//! 改动先进日志再生效；放在工厂推进到此刻之后，重放时在同一时刻再改一遍。
use super::works::Work;
use crate::authority::state::AuthorityState;
use anyhow::Result;
use mw_factory_host::charge_port;
use mw_fleet::{pocketed, Mouth, Trade};
use mw_world::BlockPos;

impl AuthorityState {
    /// 看一遍充电口和电动机，有变化就记下并改掉，再把分到的电交给载具。
    pub(in crate::authority) fn sync_current(&mut self) -> Result<()> {
        // 刚开服、车队还没认领时先不动，存档里记着的接着用。
        if self.factory.is_none() || self.decks.yard.is_none() && self.decks.any_craft() {
            return Ok(());
        }
        let met = self.plugged()?;
        let yard = self.decks.yard.as_ref();
        let motors = yard.map_or_else(Vec::new, |y| y.fleet.motors());
        let Some(host) = self.factory.as_ref() else {
            return Ok(());
        };
        let changes = host.state().current_changes(&met, &motors);
        if !changes.is_empty() {
            self.carry_works(changes.into_iter().map(Work::Current).collect())?;
            self.commit_decks(None, &Default::default(), Vec::new())?;
        }
        if let (Some(yard), Some(host)) = (self.decks.yard.as_mut(), self.factory.as_ref()) {
            yard.docked.power = met;
            yard.fleet.energize(|at| host.state().motor_share(at));
        }
        Ok(())
    }

    /// 此刻面对面的充电口。
    fn plugged(&self) -> Result<Vec<(BlockPos, BlockPos)>> {
        let (Some(yard), Some(host)) = (self.decks.yard.as_ref(), self.factory.as_ref()) else {
            return Ok(Vec::new());
        };
        let ports = host.state().charge_ports();
        if ports.iter().all(|at| pocketed(*at).is_none()) {
            return Ok(Vec::new());
        }
        let name = self.block_names_near()?;
        let mouth = |at: BlockPos| {
            let toward = charge_port(name([at.x, at.y, at.z])?)?;
            let trade = Trade::Power;
            Some(Mouth { toward, trade })
        };
        let aboard = ports.iter().filter_map(|&at| {
            let (key, cell) = pocketed(at)?;
            Some((key, cell, mouth(at)?))
        });
        Ok(yard.fleet.docked(aboard, mouth).power)
    }
}
