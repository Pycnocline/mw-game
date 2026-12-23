//! 不进厂房的大机器里，哪些要挨着控制柜、配电柜，以及柜子页面要的读数。
//!
//! 柜子和厂房里用的是同三种，规则也是同一份，见 `docs/guides/plant-parts.md`。

use mw_machine::{Diagnosis, MachineView};
use mw_mod_machine::{RigKind, RigSite};
use mw_mod_plant::{Module, PieceView};
use mw_world::{BlockPos, BlockRegistry};
use std::collections::BTreeMap;

use crate::plants::shared::MODULES;
use crate::FactoryState;

/// 要电、要控制的工位。
const WIRED: &[Module] = &[Module::Control, Module::Power];

/// 工位方块（不带 `base:`）和它要的配套。
const STATIONS: [(&str, &[Module]); 3] = [
    ("assembler_t5", WIRED),
    ("assembler_t6", WIRED),
    ("assembler_t7", WIRED),
];

/// 按方块表认出工位和柜子。
pub(crate) fn site(blocks: &dyn BlockRegistry) -> RigSite {
    let stations = STATIONS.map(|(name, needs)| (name, RigKind::Station(needs)));
    let modules = MODULES.map(|(name, kind)| (name, RigKind::Module(kind)));
    let kinds: Vec<_> = stations.into_iter().chain(modules).collect();
    RigSite::new(blocks, &kinds)
}

impl FactoryState {
    /// `pos` 这台柜子的状态；工位有自己的机器窗口，不在这里说。
    pub(crate) fn rig_piece(&self, pos: BlockPos) -> Option<PieceView> {
        let rig = self.rigs.rig(pos)?;
        let module = *rig.modules.get(&pos)?;
        let shop = &self.industry.shop;
        let runs = |p: &&BlockPos| shop.diagnose(**p) == Some(Diagnosis::Running);
        let busy = rig.stations.keys().filter(runs).count();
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
            module: Some(module),
            running: busy > 0,
            stations: rig.stations.len(),
            busy,
            modules: modules.into_iter().collect(),
            on: self.rigs.switch(pos),
            off: rig.off.len(),
            lacking: rig.lacking.values().flatten().copied().collect(),
            demand: rig.stations.keys().filter_map(draw).sum(),
            inputs: Vec::new(),
            outputs: Vec::new(),
        })
    }

    /// 机器窗口里“缺配套”的编码：23 控制柜，24 配电柜，25 上下料台，26 控制柜关着。
    pub(crate) fn unserved_code(&self, pos: BlockPos) -> u8 {
        let rig = self.rigs.rig(pos);
        let first = rig.and_then(|r| r.lacking.get(&pos)?.first());
        match first {
            Some(Module::Control) if rig.is_some_and(|r| !r.off.is_empty()) => 26,
            Some(Module::Power) => 24,
            Some(Module::Loader) => 25,
            _ => 23,
        }
    }
}
