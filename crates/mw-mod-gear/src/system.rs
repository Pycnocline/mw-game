//! 装备、背包与照明运行时系统：工具磨损修复、背包吸收过滤与照明功耗。

use crate::extra::ToolExtra;
use crate::{codec, commands, GEAR_ID};
use mw_gear::tools_accessory_slots::Loadout;
use mw_gear::tools_modular_tools_3::KitLedger;
use mw_gear::tools_tool_material_traits_later::TrainingDummy;
use mw_gear::{builtin, MaterialTable, ToolState};
use mw_runtime::{Context, Stage, System, Wake};
use mw_wear::{energy_for_ms, min_ambient, Bag, Darkness};
use std::collections::BTreeMap;

pub(crate) use crate::model::LampEntry;
pub use crate::model::{BagView, GearSnapshot, LampView, ToolEvent, ToolView};

/// 管理组装工具、背包与照明灯具的运行时系统。
pub struct GearSystem {
    pub(crate) now_ms: u64,
    pub(crate) table: MaterialTable,
    pub(crate) darkness: Darkness,
    pub(crate) tools: BTreeMap<u32, ToolState>,
    pub(crate) bags: BTreeMap<u32, Bag>,
    pub(crate) lamps: BTreeMap<u32, LampEntry>,
    pub(crate) dirty: bool,
    pub(crate) queued: Vec<ToolEvent>,
    pub(crate) extras: BTreeMap<u32, ToolExtra>,
    pub(crate) loadout: Loadout,
    pub(crate) kits: KitLedger,
    pub(crate) dummies: BTreeMap<u32, TrainingDummy>,
    pub(crate) later: crate::later::Later,
}

impl Default for GearSystem {
    fn default() -> Self {
        Self::empty()
    }
}

impl GearSystem {
    /// 构造带内建材料表与标准暗度的空装备照明系统。
    pub fn empty() -> Self {
        Self {
            now_ms: 0,
            table: builtin().expect("builtin material table must be valid"),
            darkness: Darkness::Standard,
            tools: BTreeMap::new(),
            bags: BTreeMap::new(),
            lamps: BTreeMap::new(),
            dirty: false,
            queued: Vec::new(),
            extras: BTreeMap::new(),
            loadout: Loadout::default(),
            kits: KitLedger::default(),
            dummies: BTreeMap::new(),
            later: Default::default(),
        }
    }

    pub(crate) fn any_lamp_on(&self) -> bool {
        self.lamps.values().any(|l| l.lamp.on)
    }

    pub(crate) fn settle(&mut self, now: u64) {
        let dt = now.saturating_sub(self.now_ms);
        if dt == 0 {
            return;
        }
        for entry in self.lamps.values_mut().filter(|e| e.lamp.on) {
            entry.on_ms = entry.on_ms.saturating_add(dt);
        }
        self.regen(dt);
        self.now_ms = now;
    }

    fn wake(&self) -> Wake {
        if self.dirty || !self.queued.is_empty() || self.any_lamp_on() {
            Wake::EveryTick
        } else {
            Wake::Idle
        }
    }
}

impl System for GearSystem {
    type Snapshot = GearSnapshot;

    fn name(&self) -> &'static str {
        GEAR_ID
    }

    fn stage(&self) -> Stage {
        Stage::Sim
    }

    fn writes(&self) -> &[&'static str] {
        &["base:tool_wear", "base:bag_inventory", "base:lamp_energy"]
    }

    fn wake_after_command(&self, _: u64) -> Option<Wake> {
        Some(self.wake())
    }

    fn first_wake(&self) -> Wake {
        Wake::Idle
    }

    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let previous = self.now_ms;
        self.settle(ctx.now_ms());
        for ev in self.queued.drain(..) {
            ctx.emit(ev);
        }
        if self.dirty || self.now_ms != previous {
            self.dirty = false;
            ctx.changed();
        }
        self.wake()
    }

    fn command(&mut self, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        commands::exec_cmd(self, now_ms, payload)
    }

    fn snapshot(&self) -> GearSnapshot {
        let ambient = min_ambient(self.darkness);
        let tools: Vec<ToolView> = self
            .tools
            .iter()
            .filter_map(|(&id, t)| {
                let ex = self.extras.get(&id);
                let (stats, _) = crate::extra::effective(&self.table, t, ex)?;
                Some(ToolView {
                    id,
                    shape: t.parts.shape,
                    hardness: stats.hardness,
                    efficiency: stats.efficiency,
                    durability: stats.durability,
                    wear: t.wear,
                    broken: t.is_broken(stats.durability),
                    haste_percent: ex.map_or(0, |e| e.mods.haste_percent()),
                    reinforce_percent: ex.map_or(0, |e| e.mods.reinforce_percent()),
                    timber: ex.is_some_and(|e| e.mods.has_timber()),
                })
            })
            .collect();
        let bags: Vec<BagView> = self
            .bags
            .iter()
            .map(|(&id, b)| {
                let used_slots = b.slots.iter().flatten().count();
                let item_total = b.slots.iter().flatten().map(|(_, n)| u64::from(*n)).sum();
                BagView {
                    id,
                    tier: b.tier,
                    capacity: b.slots.len(),
                    used_slots,
                    item_total,
                }
            })
            .collect();
        let mut total_lamp_energy = 0u64;
        let lamps: Vec<LampView> = self
            .lamps
            .iter()
            .map(|(&id, e)| {
                let energy_used = energy_for_ms(e.lamp.tier, e.on_ms);
                total_lamp_energy = total_lamp_energy.saturating_add(energy_used);
                LampView {
                    id,
                    tier: e.lamp.tier,
                    on: e.lamp.on,
                    lit_count: e.lamp.lit_cells(e.origin, e.facing).len(),
                    energy_used,
                }
            })
            .collect();
        GearSnapshot {
            now_ms: self.now_ms,
            darkness: self.darkness,
            min_outdoors: ambient.outdoors,
            min_caves: ambient.caves,
            tool_count: tools.len(),
            bag_count: bags.len(),
            lamp_count: lamps.len(),
            total_lamp_energy,
            tools,
            bags,
            lamps,
            trinkets: crate::outfit::view(&self.loadout),
            dummies: crate::outfit::dummies(&self.dummies, self.now_ms),
            later: crate::later::view(&self.later, &self.table, self.now_ms),
        }
    }

    fn save(&self) -> Vec<u8> {
        codec::save_state(self)
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        codec::restore_state(self.version(), version, bytes)
    }
}
