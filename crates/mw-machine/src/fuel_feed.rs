//! Generators that burn fluid. The block is also a machine with one input tank,
//! so pipes reach it like any machine. A [`FuelFeed`] client moves fluid from that
//! tank into the generator's fuel buffer whenever the plant solves, so the burn
//! rate follows game time and not the caller's update rate.

use crate::power_blocks::Terminal;
use crate::recipe::FluidId;
use crate::{Factory, Machine};
use mw_power::{Energy, Grid, LoadReq, Power, PowerClient};
use std::collections::BTreeMap;
use std::sync::{RwLock, Weak};

/// What a fluid generator burns: milliunits per millilitre for each fuel, and
/// the largest fuel buffer it keeps filled from the tank. A fuel cell also takes
/// an oxidiser from the second input tank and puts a product in the first output
/// tank; each is a fluid and thousandths of a millilitre per millilitre of fuel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FluidFuel {
    pub values: Vec<(FluidId, Energy)>,
    pub buffer: Energy,
    pub oxidizer: Option<(FluidId, u64)>,
    pub product: Option<(FluidId, u64)>,
}

pub(crate) struct FuelFeed {
    machine: Weak<RwLock<Machine>>,
    source: usize,
    fuel: FluidFuel,
}

impl PowerClient for FuelFeed {
    fn refuel(&mut self, grid: &mut Grid, _now_ms: u64) {
        let Some(cell) = self.machine.upgrade() else {
            return;
        };
        let have = grid.fuel(self.source);
        if have >= self.fuel.buffer {
            return;
        }
        let machine = cell.read().unwrap_or_else(|e| e.into_inner());
        let Some(tank) = machine.tanks_in.first() else {
            return;
        };
        let mut tank = tank.write().unwrap_or_else(|e| e.into_inner());
        let Some((fluid, amount)) = tank.contents() else {
            return;
        };
        let Some(&(_, per_ml)) = self.fuel.values.iter().find(|(f, _)| *f == fluid) else {
            return;
        };
        let want = (self.fuel.buffer - have).div_ceil(per_ml.max(1));
        let mut ml = want.min(u64::from(amount));
        let mut oxy = None;
        if let Some((f, pm)) = self.fuel.oxidizer {
            let Some(t) = machine.tanks_in.get(1) else {
                return;
            };
            let t = t.write().unwrap_or_else(|e| e.into_inner());
            match t.contents() {
                Some((have_f, n)) if have_f == f && pm > 0 => {
                    ml = ml.min(u64::from(n) * 1000 / pm);
                }
                Some(_) | None if pm > 0 => return,
                _ => {}
            }
            oxy = Some((f, pm));
        }
        let mut out = None;
        if let Some((f, pm)) = self.fuel.product {
            if let Some(t) = machine.tanks_out.first() {
                let t = t.write().unwrap_or_else(|e| e.into_inner());
                // A full or foreign product tank stops the burn instead of voiding it.
                if t.contents().is_some_and(|c| c.0 != f) {
                    return;
                }
                if let Some(fit) = (u64::from(t.space()) * 1000).checked_div(pm) {
                    ml = ml.min(fit);
                }
                out = Some((f, pm));
            }
        }
        if ml == 0 {
            return;
        }
        tank.drain(ml as u32);
        if let (Some((_, pm)), Some(t)) = (oxy, machine.tanks_in.get(1)) {
            t.write()
                .unwrap_or_else(|e| e.into_inner())
                .drain((ml * pm).div_ceil(1000) as u32);
        }
        if let (Some((f, pm)), Some(t)) = (out, machine.tanks_out.first()) {
            let _ = t
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .fill(f, (ml * pm / 1000) as u32);
        }
        grid.add_fuel(self.source, ml * per_ml);
    }

    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        Vec::new()
    }

    fn next_event_ms(&self, _now_ms: u64) -> Option<u64> {
        None
    }

    fn step(&mut self, _now_ms: u64, _granted: &[Power]) {}
}

impl Factory {
    /// Give every fluid generator that has both its machine and its source a feed.
    /// A feed is kept while the same machine and source stay in place, and a feed
    /// whose machine is gone does nothing.
    pub(crate) fn refresh_fuel_feeds(&mut self) {
        let mut wanted = BTreeMap::new();
        for pos in self.power.positions() {
            let Some(Terminal::Source(source, block)) = self.power.terminal(pos).copied() else {
                continue;
            };
            let (Some(fuel), Some(id)) =
                (self.power.fluid_fuel(block), self.machines.machine_at(pos))
            else {
                continue;
            };
            wanted.insert(pos, (id, source, fuel.clone()));
        }
        self.power.feeds.retain(|pos, &mut (id, source)| {
            wanted
                .get(pos)
                .is_some_and(|&(i, s, _)| (i, s) == (id, source))
        });
        for (pos, (id, source, fuel)) in wanted {
            if self.power.feeds.get(&pos) == Some(&(id, source)) {
                continue;
            }
            let Some(machine) = self.plant.machine_handle(id) else {
                continue;
            };
            self.plant.add_client(Box::new(FuelFeed {
                machine,
                source,
                fuel,
            }));
            self.power.feeds.insert(pos, (id, source));
        }
    }
}
