//! 工位组：同型号同配方的设备与它们的合批。

use std::collections::BTreeSet;

use mw_machine::{Mode, Recipe};

use crate::ledger::{Res, Stock};

/// 设备坐标，只用作身份与固定顺序。
pub type DeviceKey = [mw_coord::Coord; 3];

/// 工位组身份：设备型号与配方编号。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct GroupId {
    /// 设备型号。
    pub model: String,
    /// 配方编号。
    pub recipe: u32,
}

/// 同一时刻开工、进度相同的若干批。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cohort {
    /// 开工刻号。
    pub started: u64,
    /// 已推进毫秒。
    pub progress_ms: u64,
    /// 批数。
    pub count: u64,
    /// 开工时锁定的单批产出。
    pub outputs: Vec<(Res, u64)>,
}

/// 一个工位组。
#[derive(Clone, Debug)]
pub struct Group {
    pub(crate) recipe: Recipe,
    pub(crate) mode: Mode,
    pub(crate) devices: BTreeSet<DeviceKey>,
    pub(crate) running: Vec<Cohort>,
}

impl Group {
    /// 单批每秒用电。
    pub fn power(&self) -> u64 {
        self.mode.power
    }

    /// 组内台数。
    pub fn devices(&self) -> u64 {
        self.devices.len() as u64
    }

    /// 在制合批。
    pub fn cohorts(&self) -> &[Cohort] {
        &self.running
    }

    /// 在制批数。
    pub fn busy(&self) -> u64 {
        self.running.iter().map(|c| c.count).sum()
    }

    /// 单批投料。
    pub fn inputs(&self) -> impl Iterator<Item = (Res, u64)> + '_ {
        let items = self.recipe.inputs.iter();
        let fluids = self.recipe.fluids.inputs.iter();
        items
            .map(|&(i, n)| (Res::Item(i), u64::from(n)))
            .chain(fluids.map(|&(f, n)| (Res::Fluid(f), u64::from(n))))
    }

    /// 配方标称单批产出。
    pub fn nominal_outputs(&self) -> Vec<(Res, u64)> {
        let items = self.recipe.outputs.iter();
        let fluids = self.recipe.fluids.outputs.iter();
        items
            .map(|&(i, n)| (Res::Item(i), u64::from(n)))
            .chain(fluids.map(|&(f, n)| (Res::Fluid(f), u64::from(n))))
            .collect()
    }

    /// 撤销超出台数的批次：进度最少、开工最晚的先撤，料退回库存。
    pub(crate) fn trim(&mut self, stock: &mut Stock, reserved: &mut Stock) {
        let mut excess = self.busy().saturating_sub(self.devices());
        while excess > 0 {
            let youngest = self
                .running
                .iter()
                .enumerate()
                .min_by_key(|(_, c)| (c.progress_ms, u64::MAX - c.started))
                .map(|(i, _)| i);
            let Some(at) = youngest else {
                break;
            };
            let n = self.running[at].count.min(excess);
            for (res, k) in self.inputs().collect::<Vec<_>>() {
                crate::ledger::add(stock, res, k * n);
            }
            for &(res, k) in &self.running[at].outputs {
                crate::ledger::take(reserved, res, k * n);
            }
            self.running[at].count -= n;
            excess -= n;
            self.running.retain(|c| c.count > 0);
        }
    }
}
