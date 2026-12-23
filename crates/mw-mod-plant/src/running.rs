//! 厂里某一台设备此刻在不在干活，给画面用。
//!
//! 同型号的设备合成一组推进，只记得组里有几批在做，不记哪一台在做；
//! 这里按位置从前往后数，前几台算在干活，所以停一批只会让最后一台停下。

use mw_plant_line::Res;
use mw_plant_parts::Module;
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};

use crate::hall::Hall;
use crate::site::PlantSite;
use crate::view::PieceView;

impl PlantSite {
    /// `pos` 这台设备在不在干活；配套组件看它那一组。不是成形厂房里的设备为 `None`。
    pub fn device_running(&self, pos: BlockPos) -> Option<bool> {
        let hall = self.halls.values().find(|h| h.pieces.contains_key(&pos))?;
        let rig = hall.rigs.of(pos)?;
        if rig.modules.contains_key(&pos) {
            return Some(rig.stations.keys().any(|&p| self.runs(hall, p)));
        }
        Some(self.runs(hall, pos))
    }

    fn runs(&self, hall: &Hall, pos: BlockPos) -> bool {
        let Some(index) = hall.devices.get(&pos) else {
            return false;
        };
        let Some(spec) = self.catalog.devices.get(*index) else {
            return false;
        };
        let mut groups = hall.line.groups();
        let own = groups.find(|(id, _)| id.model == spec.model && id.recipe == spec.recipe.id);
        let ahead = || hall.devices.range(..pos).filter(|(_, i)| *i == index);
        own.is_some_and(|(_, group)| group.busy() > ahead().count() as u64)
    }

    /// `pos` 这个组件的状态；不是成形厂房里的设备或配套为 `None`。
    pub fn piece_view(&self, pos: BlockPos) -> Option<PieceView> {
        let mut halls = self.halls.iter();
        let (&terminal, hall) = halls.find(|(_, h)| h.pieces.contains_key(&pos))?;
        let rig = hall.rigs.of(pos)?;
        let module = rig.modules.get(&pos).copied();
        let ready = rig
            .stations
            .iter()
            .filter(|(p, _)| !rig.lacking.contains_key(p));
        let spec = |i: &usize| self.catalog.devices.get(*i);
        let demand = ready.filter_map(|(_, i)| spec(i)?.recipe.modes.first());
        let mut modules: BTreeMap<Module, usize> = BTreeMap::new();
        for &m in rig.modules.values() {
            *modules.entry(m).or_default() += 1;
        }
        let shown = rig
            .stations
            .iter()
            .filter(|(p, _)| module.is_some() || **p == pos);
        let (mut inputs, mut outputs) = (BTreeSet::new(), BTreeSet::new());
        for recipe in shown.filter_map(|(_, i)| Some(&spec(i)?.recipe)) {
            let item = |&(id, _): &(u32, u32)| Res::Item(id);
            let fluid = |&(id, _): &(u32, u32)| Res::Fluid(id);
            inputs.extend(recipe.inputs.iter().map(item));
            inputs.extend(recipe.fluids.inputs.iter().map(fluid));
            outputs.extend(recipe.outputs.iter().map(item));
            outputs.extend(recipe.fluids.outputs.iter().map(fluid));
        }
        let ledger = &hall.line.ledger;
        let held = |res: Res| {
            let n: u64 = [&ledger.stock, &ledger.ready]
                .iter()
                .filter_map(|s| s.get(&res))
                .sum();
            (res, n)
        };
        let lacking = match module {
            Some(_) => rig.lacking.values().flatten().copied().collect(),
            None => rig.lacking.get(&pos).cloned().unwrap_or_default(),
        };
        let busy = rig.stations.keys().filter(|&&p| self.runs(hall, p)).count();
        Some(PieceView {
            terminal,
            module,
            running: self.device_running(pos)?,
            stations: rig.stations.len(),
            busy,
            modules: modules.into_iter().collect(),
            on: self.switch(pos),
            off: rig.off.len(),
            lacking,
            demand: demand.map(|m| m.power).sum(),
            inputs: inputs.into_iter().map(held).collect(),
            outputs: outputs.into_iter().map(held).collect(),
        })
    }
}
