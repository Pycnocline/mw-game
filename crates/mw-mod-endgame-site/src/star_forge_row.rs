//! 一台成形恒星熔炉的运转：烧燃料、收产物、给空舱下料。
//!
//! 燃烧档自动定：等离子舱有活时是 3（它的最低要求），否则是 1。

use crate::star_forge::StarForgeReading;
use crate::star_forge_ids::{StarForgeIds, BATCH_ML, BATCH_MS, SMELT_TEMP};
use crate::star_forge_port::{self as port, Port};
use mw_endgame::star_forge::{Bay, Chamber, Forge, Order, Recipe};
use mw_machine::Factory;
use mw_structure::Facing;
use std::collections::BTreeMap;

/// 核心里备到这么多份就不再从燃料口取。
const FUEL_BUFFER: u64 = 200;
const IDLE_LEVEL: u8 = 1;
const PLASMA_LEVEL: u8 = 3;

pub(crate) fn idle(o: &Option<Order>) -> bool {
    o.as_ref()
        .is_none_or(|o| o.waiting == 0 && o.running.is_empty())
}

pub(crate) const RECIPE: Recipe = Recipe {
    temp: SMELT_TEMP,
    time_ms: BATCH_MS,
};

/// 一台成形熔炉。
pub(crate) struct Row {
    pub(crate) forge: Forge,
    /// 控制器朝向。
    pub facing: Facing,
    /// 与 `forge.chambers` 同序：舱位序号，和这一轮做的产物编号。
    pub(crate) slots: Vec<(u8, u32)>,
    /// 已做出、热锭出口还放不下的物品。
    pub(crate) owed: BTreeMap<u32, u64>,
    /// 同上，熔融金属和等离子，按出口分，毫升。
    pub(crate) owed_ml: BTreeMap<(u8, u32), u64>,
    ports: [Port; port::COUNT],
    /// 下一轮从哪个舱开始下料：轮着来，料少时各舱都吃得到。
    pub(crate) turn: u64,
    last_ms: u64,
}

impl Row {
    pub fn new(now: u64) -> Self {
        Self {
            forge: Forge::new(&[]),
            facing: Facing::North,
            slots: Vec::new(),
            owed: BTreeMap::new(),
            owed_ml: BTreeMap::new(),
            ports: Default::default(),
            turn: 0,
            last_ms: now,
        }
    }

    pub fn set_ports(&mut self, at: [Option<mw_world::BlockPos>; port::COUNT]) {
        for (port, pos) in self.ports.iter_mut().zip(at) {
            port.set(pos);
        }
    }

    /// 装着的舱（舱位序号与种类）。舱位和种类都没变的保留在制批次，其余的批次作废。
    pub fn set_bays(&mut self, bays: &[(u8, Bay)]) {
        let mut old: Vec<(Chamber, (u8, u32))> = std::mem::take(&mut self.forge.chambers)
            .into_iter()
            .zip(std::mem::take(&mut self.slots))
            .collect();
        for &(slot, bay) in bays {
            let kept = old
                .iter()
                .position(|(c, s)| s.0 == slot && c.bay == bay)
                .map(|i| old.swap_remove(i));
            let (chamber, at) = kept.unwrap_or((Chamber { bay, order: None }, (slot, 0)));
            self.forge.chambers.push(chamber);
            self.slots.push(at);
        }
    }

    pub fn relink(&mut self, factory: &Factory) {
        self.ports.iter_mut().for_each(|p| p.relink(factory));
    }

    pub fn lit(&self) -> bool {
        self.forge.core.lit()
    }

    pub fn reading(&self) -> StarForgeReading {
        let orders = self.forge.chambers.iter().filter_map(|c| c.order.as_ref());
        StarForgeReading {
            lit: self.forge.core.lit(),
            fuel: self.forge.core.stock(),
            level: self.forge.core.level(),
            bays: self.forge.chambers.len(),
            running: orders.map(|o| o.running.len() as u64).sum(),
            batches: self.forge.core.batches(),
        }
    }

    /// 走到 `now`：烧燃料与批次、收产物、补燃料、点火、给空舱下料。
    pub fn service(&mut self, now: u64, ids: &StarForgeIds) {
        let dt = now.saturating_sub(self.last_ms);
        self.last_ms = now;
        self.forge.advance(u32::try_from(dt).unwrap_or(u32::MAX));
        self.collect();
        self.unload();
        self.refuel_core(ids);
        self.start(ids);
    }

    fn collect(&mut self) {
        for (c, &(_, made)) in self.forge.chambers.iter_mut().zip(&self.slots) {
            let Some(o) = c.order.as_mut().filter(|o| o.done > 0) else {
                continue;
            };
            let n = u64::from(std::mem::take(&mut o.done));
            let ml = n * u64::from(BATCH_ML);
            let out = match c.bay {
                Bay::Smelt => {
                    let owed = self.owed.entry(made).or_default();
                    *owed = owed.saturating_add(n);
                    continue;
                }
                Bay::Melt => port::MOLTEN_OUT,
                Bay::Plasma => port::PLASMA_OUT,
            };
            let owed = self.owed_ml.entry((out as u8, made)).or_default();
            *owed = owed.saturating_add(ml);
        }
    }

    fn unload(&mut self) {
        let owed = &mut self.owed;
        self.ports[port::HOT_OUT].with(|m| {
            owed.retain(|&item, n| {
                let put = m.output.insert(item, u32::try_from(*n).unwrap_or(u32::MAX));
                *n -= u64::from(put);
                *n > 0
            });
        });
        let ports = &self.ports;
        self.owed_ml.retain(|&(out, fluid), ml| {
            *ml -= ports
                .get(usize::from(out))
                .map_or(0, |p| p.pour(fluid, *ml));
            *ml > 0
        });
    }

    fn refuel_core(&mut self, ids: &StarForgeIds) {
        let stock = self.forge.core.stock();
        let Some(fuel) = ids.fuel.filter(|_| stock < FUEL_BUFFER) else {
            return;
        };
        let want = (FUEL_BUFFER - stock) as u32;
        if let Some(got) = self.ports[port::FUEL].with(|m| m.input.extract(fuel, want)) {
            self.forge.core.feed(u64::from(got));
        }
    }

    /// 这种舱的产物出口是不是还欠着货；欠着就先不开新批。
    fn blocked(&self, bay: Bay) -> bool {
        let owes = |out: usize| self.owed_ml.keys().any(|k| usize::from(k.0) == out);
        match bay {
            Bay::Smelt => !self.owed.is_empty(),
            Bay::Melt => owes(port::MOLTEN_OUT),
            Bay::Plasma => owes(port::PLASMA_OUT),
        }
    }

    /// 现在能给这种舱下料吗。
    fn has_feed(&self, bay: Bay, ids: &StarForgeIds) -> bool {
        if self.blocked(bay) {
            return false;
        }
        if bay == Bay::Plasma {
            return ids
                .plasma
                .is_some_and(|(gas, _)| self.ports[port::FLUID_IN].holds_batch(gas, BATCH_ML));
        }
        self.ports[port::ITEM_IN].with(|m| {
            let items = m.input.items();
            items
                .into_iter()
                .any(|(item, _)| ids.ores(bay).iter().any(|&(o, _)| o == item))
        }) == Some(true)
    }

    fn start(&mut self, ids: &StarForgeIds) {
        let chambers = &self.forge.chambers;
        // 熄火时停在舱里的批次也算活：补上燃料要能接着走。
        let busy = chambers.iter().any(|c| !idle(&c.order));
        let feed = chambers
            .iter()
            .any(|c| idle(&c.order) && self.has_feed(c.bay, ids));
        let plasma = chambers
            .iter()
            .any(|c| c.bay == Bay::Plasma && (!idle(&c.order) || self.has_feed(c.bay, ids)));
        let level = if plasma { PLASMA_LEVEL } else { IDLE_LEVEL };
        // 活做完了也要降回去，高档费燃料。
        if self.forge.core.lit() {
            self.forge.core.set_level(level);
        }
        if !busy && !feed {
            return;
        }
        if !self.forge.core.lit() && self.forge.core.ignite(level, &self.forge.perks).is_err() {
            return;
        }
        let count = self.forge.chambers.len();
        let first = self.turn as usize % count.max(1);
        let mut loaded = false;
        for i in (0..count).map(|k| (first + k) % count) {
            let bay = self.forge.chambers[i].bay;
            if !idle(&self.forge.chambers[i].order) || self.blocked(bay) {
                continue;
            }
            let cap = bay.parallel(self.forge.core.level(), &self.forge.perks);
            if let Some((n, made)) = self.take_input(bay, cap, ids) {
                self.slots[i].1 = made;
                self.forge.order(i, n, RECIPE);
                loaded = true;
            }
        }
        if loaded {
            self.turn = self.turn.wrapping_add(1);
        }
    }

    /// 从进料口取最多 `cap` 批，返回批数和产物编号。
    fn take_input(&self, bay: Bay, cap: u32, ids: &StarForgeIds) -> Option<(u32, u32)> {
        if bay == Bay::Plasma {
            let (gas, out) = ids.plasma?;
            let n = self.ports[port::FLUID_IN].draw_batches(gas, BATCH_ML, cap);
            return (n > 0).then_some((n, out));
        }
        self.ports[port::ITEM_IN].with(|m| {
            ids.ores(bay).iter().find_map(|&(ore, made)| {
                let n = m.input.extract(ore, cap);
                (n > 0).then_some((n, made))
            })
        })?
    }

    /// 下一次要结算的时刻：最早完工的批次，或下一个整秒。
    pub fn next_ms(&self) -> u64 {
        let tick = (self.last_ms / 1000 + 1) * 1000;
        let orders = self.forge.chambers.iter().filter_map(|c| c.order.as_ref());
        orders
            .flat_map(|o| o.running.iter())
            .map(|&left| self.last_ms + u64::from(left))
            .fold(tick, u64::min)
    }
}
