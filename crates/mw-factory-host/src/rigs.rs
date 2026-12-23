//! 不进厂房的大机器里，哪些要挨着控制柜、配电柜和工序段，以及柜子页面要的读数。
//!
//! 工序段是某种机器自己的一截（例如铸造线的冷却隧道），也算配套；柜子和厂房里用的是同三种，规则也是同一份，见 `docs/guides/plant-parts.md`。

use mw_machine::{Diagnosis, MachineView};
use mw_mod_machine::{RigKind, RigSite};
use mw_mod_plant::{Module, PieceView};
use mw_world::{BlockPos, BlockRegistry};
use std::collections::BTreeMap;

use crate::plants::shared::MODULES;
use crate::FactoryState;

/// 控制柜、配电柜，再加这几段工序。
macro_rules! stages {
    ($($name:literal),*) => {
        &[Module::Control, Module::Power, $(Module::Stage($name)),*]
    };
}

/// 控制柜，再加这几段工序。
macro_rules! grid {
    ($($name:literal),*) => {
        &[Module::Control, $(Module::Stage($name)),*]
    };
}

/// 工位方块（不带 `base:`）和它要的配套。变压器自己就是电网的一段，不要配电柜。
const STATIONS: [(&str, &[Module]); 26] = [
    ("assembler_t5", stages!()),
    ("assembler_t6", stages!()),
    ("assembler_t7", stages!()),
    ("melter_t5", stages!("melt_teemer")),
    (
        "caster_t5",
        stages!("cast_moulder", "cast_cooler", "cast_shaker"),
    ),
    ("alloyer_t5", stages!("vacuum_pumps")),
    ("crusher_t5", stages!("grind_feeder", "grind_cyclone")),
    ("lathe_t5", stages!("tool_magazine")),
    (
        "press_t5",
        stages!("mill_furnace", "mill_cooling", "mill_coiler"),
    ),
    ("wire_drawer_t5", stages!("rod_payoff", "rod_spooler")),
    (
        "former_t5",
        stages!("strip_uncoiler", "weld_cooler", "weld_saw"),
    ),
    ("separator_t5", stages!("slurry_tank")),
    ("separator_t6", stages!("slurry_tank")),
    ("recycler_t5", stages!("scrap_conveyor", "scrap_sorter")),
    ("bulk_furnace_t1", stages!("bulk_hopper", "bulk_tap")),
    ("bulk_furnace_t2", stages!("bulk_hopper", "bulk_tap")),
    ("bulk_furnace_t3", stages!("bulk_hopper", "bulk_tap")),
    ("dense_compressor", stages!("press_pump", "seed_loader")),
    (
        "star_fuel_synthesizer",
        stages!("ring_injector", "fuel_canner"),
    ),
    ("hot_medium_cooler", stages!("coolant_pump")),
    ("bulk_drill_t1", stages!("drill_power", "drill_shaker")),
    ("bulk_drill_t2", stages!("drill_power", "drill_shaker")),
    ("bulk_drill_t3", stages!("drill_power", "drill_shaker")),
    ("transformer_t5", grid!("breaker_bay")),
    ("transformer_t6", grid!("gas_breakers")),
    ("transformer_t7", grid!("cold_station")),
];

/// 可加可不加的工序段：没有它也开工，压板线多一台机架一批多压几份。
pub(crate) const EXTRAS: [&str; 1] = ["mill_stand"];

/// `name`（不带 `base:`）是不是某种大机器的工序段，或没有机器窗口的工位（变压器）。
pub(crate) fn has_page(name: &str) -> bool {
    let named = |m: &Module| matches!(m, Module::Stage(stage) if *stage == name);
    let page = |(block, needs): &(&str, &[Module])| {
        is_grid(needs) && *block == name || needs.iter().any(named)
    };
    EXTRAS.contains(&name) || STATIONS.iter().any(page)
}

/// 哪些机器用得上工序段 `name`；都不带 `base:`。
pub(crate) fn hosts_of(name: &str) -> impl Iterator<Item = &'static str> + '_ {
    let named = move |m: &Module| matches!(m, Module::Stage(stage) if *stage == name);
    // 可加可不加的只有压板线的机架。
    let extra = EXTRAS.contains(&name).then_some("press_t5");
    let needed = STATIONS
        .iter()
        .filter(move |(_, needs)| needs.iter().any(named));
    needed.map(|(block, _)| *block).chain(extra)
}

/// 这种工位是变压器：不要配电柜。
fn is_grid(needs: &[Module]) -> bool {
    !needs.contains(&Module::Power)
}

/// 按方块表认出工位和柜子。
pub(crate) fn site(blocks: &dyn BlockRegistry) -> RigSite {
    let stations = STATIONS.map(|(name, needs)| (name, RigKind::Station(needs)));
    let modules = MODULES.map(|(name, kind)| (name, RigKind::Module(kind)));
    // 工序段的方块名就是它在规则里的名字。
    let stages = STATIONS.into_iter().flat_map(|(_, needs)| needs);
    let stages: BTreeMap<_, _> = stages
        .filter_map(|&m| match m {
            Module::Stage(name) => Some((name, RigKind::Module(m))),
            _ => None,
        })
        .collect();
    let extras = EXTRAS.map(|name| (name, RigKind::Module(Module::Stage(name))));
    let kinds: Vec<_> = stations
        .into_iter()
        .chain(modules)
        .chain(stages)
        .chain(extras)
        .collect();
    RigSite::new(blocks, &kinds)
}

impl FactoryState {
    /// `pos` 这台柜子、工序段或变压器的状态；别的工位有自己的机器窗口，不在这里说。
    pub(crate) fn rig_piece(&self, pos: BlockPos) -> Option<PieceView> {
        let rig = self.rigs.rig(pos)?;
        let module = rig.modules.get(&pos).copied();
        let shop = &self.industry.shop;
        if module.is_none() && shop.read_machine(pos, |_| ()).is_some() {
            return None;
        }
        let lacking = match module {
            Some(_) => rig.lacking.values().flatten().copied().collect(),
            None => rig.lacking.get(&pos).cloned().unwrap_or_default(),
        };
        let busy = rig.stations.keys().filter(|p| self.works(**p)).count();
        let mut modules: BTreeMap<Module, usize> = BTreeMap::new();
        for &m in rig.modules.values() {
            *modules.entry(m).or_default() += 1;
        }
        // 正在做的那批用多少电；没开工的不算。
        let draw = |p: &BlockPos| {
            shop.read_machine(*p, |m| m.batches().iter().map(|b| b.power).sum::<u64>())
        };
        Some(PieceView {
            terminal: pos,
            module,
            running: module.map_or_else(|| self.works(pos), |_| busy > 0),
            stations: rig.stations.len(),
            busy,
            modules: modules.into_iter().collect(),
            on: self.rigs.switch(pos),
            off: rig.off.len(),
            lacking,
            demand: rig.stations.keys().filter_map(draw).sum(),
            inputs: Vec::new(),
            outputs: Vec::new(),
        })
    }

    /// `pos` 是一件配套的主格：点它开的是它自己的页面，哪怕这一格也通着工位的机器（压板线）。
    pub fn is_rig_module(&self, pos: BlockPos) -> bool {
        let rig = self.rigs.rig(pos);
        rig.is_some_and(|r| r.modules.contains_key(&pos))
    }

    /// 缺配套的批量钻机停下，配齐的接着钻。
    pub(crate) fn hold_drills(&mut self) {
        let rigs = &self.rigs;
        self.drills.hold(|pos| rigs.is_unserved(pos));
    }

    fn works(&self, station: BlockPos) -> bool {
        let shop = &self.industry.shop;
        shop.diagnose(station) == Some(Diagnosis::Running)
            || shop.factory.cables.is_joined(station)
            || self.drills.drilling(station)
    }

    /// `pos` 是配套，而且它那一组里有工位在干活。
    pub(crate) fn rig_module_runs(&self, pos: BlockPos) -> bool {
        let rig = self.rigs.rig(pos).filter(|r| r.modules.contains_key(&pos));
        rig.is_some_and(|r| r.stations.keys().any(|p| self.works(*p)))
    }

    /// 机器窗口里“缺配套”的编码和要写进去的物品：
    /// 23 控制柜，24 配电柜，25 上下料台，26 控制柜关着，28 工序段。
    pub(crate) fn unserved_reason(&self, pos: BlockPos) -> (u8, Option<String>) {
        let rig = self.rigs.rig(pos);
        let first = rig.and_then(|r| r.lacking.get(&pos)?.first());
        let code = match first {
            Some(Module::Stage(name)) => return (28, Some((*name).into())),
            Some(Module::Control) if rig.is_some_and(|r| !r.off.is_empty()) => 26,
            Some(Module::Power) => 24,
            Some(Module::Loader) => 25,
            _ => 23,
        };
        (code, None)
    }
}
