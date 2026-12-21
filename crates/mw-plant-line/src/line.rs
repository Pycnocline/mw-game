//! 一间厂房的整体推进。

use std::collections::BTreeMap;

use mw_machine::Recipe;

use crate::group::{Cohort, DeviceKey, Group, GroupId};
use crate::ledger::{add, flow, take, Ledger, Port, Res};
use crate::progress::{progress, push};

/// 游戏刻长度。
pub const TICK_MS: u64 = 50;

/// 本段游戏时间内由调用方给出的条件。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Conditions {
    /// 可用电力（单位每秒）。
    pub power: u64,
    /// 允许开工的工位组与单批实际产出；未列出的组不开新批，在制批次照常。
    /// 产出为空表示按配方标称。
    pub open: BTreeMap<GroupId, Vec<(Res, u64)>>,
}

/// 本刻可开工的组：最小设备坐标、组身份、单批产出。
type Open = (DeviceKey, GroupId, Vec<(Res, u64)>);

/// 一间厂房的工位组与物料账。
#[derive(Clone, Debug, Default)]
pub struct Line {
    pub(crate) groups: BTreeMap<GroupId, Group>,
    /// 物料账。
    pub ledger: Ledger,
    /// 入口合计吞吐。
    pub intake: Port,
    /// 出口合计吞吐。
    pub output: Port,
    /// 每种产物的出库缓冲上限。
    pub buffer: u64,
    intake_credit: u64,
    output_credit: u64,
    remainder_ms: u64,
    tick: u64,
}

impl Line {
    /// 空厂房。
    pub fn new(intake: Port, output: Port, buffer: u64) -> Self {
        Self {
            intake,
            output,
            buffer,
            ..Self::default()
        }
    }

    pub(crate) fn counters(&self) -> [u64; 4] {
        [
            self.intake_credit,
            self.output_credit,
            self.remainder_ms,
            self.tick,
        ]
    }

    pub(crate) fn set_counters(&mut self, v: [u64; 4]) {
        [
            self.intake_credit,
            self.output_credit,
            self.remainder_ms,
            self.tick,
        ] = v;
    }

    /// 读取工位组。
    pub fn group(&self, id: &GroupId) -> Option<&Group> {
        self.groups.get(id)
    }

    /// 全部工位组。
    pub fn groups(&self) -> impl Iterator<Item = (&GroupId, &Group)> {
        self.groups.iter()
    }

    /// 交给入口。
    pub fn offer(&mut self, res: Res, n: u64) {
        add(&mut self.ledger.inbound, res, n);
    }

    /// 宿主取走已交付的货。
    pub fn collect(&mut self, res: Res, n: u64) {
        take(&mut self.ledger.delivered, res, n);
    }

    /// 装一台设备。坐标已在任何组中时先移走。配方取第 `mode` 档速度。
    pub fn add_device(
        &mut self,
        at: DeviceKey,
        model: &str,
        recipe: &Recipe,
        mode: usize,
    ) -> Result<GroupId, &'static str> {
        let chosen = recipe
            .modes
            .get(mode)
            .copied()
            .filter(|_| recipe.is_valid());
        let chosen = chosen.ok_or("配方缺少有效的速度档")?;
        self.remove_device(at);
        let id = GroupId {
            model: model.to_owned(),
            recipe: recipe.id,
        };
        let group = self.groups.entry(id.clone()).or_insert_with(|| Group {
            recipe: recipe.clone(),
            mode: chosen,
            devices: Default::default(),
            running: Vec::new(),
        });
        group.devices.insert(at);
        Ok(id)
    }

    /// 拆一台设备：台数减一，仅当在制批数超过台数时撤销一批。
    pub fn remove_device(&mut self, at: DeviceKey) -> bool {
        let Some((id, group)) = self
            .groups
            .iter_mut()
            .find(|(_, g)| g.devices.contains(&at))
        else {
            return false;
        };
        let id = id.clone();
        group.devices.remove(&at);
        group.trim(&mut self.ledger.stock, &mut self.ledger.reserved);
        if group.devices.is_empty() {
            self.groups.remove(&id);
        }
        true
    }

    /// 推进 `ms` 毫秒游戏时间；不足一刻的部分留到下次。
    pub fn advance(&mut self, ms: u64, conditions: &Conditions) {
        self.remainder_ms += ms;
        while self.remainder_ms >= TICK_MS {
            self.remainder_ms -= TICK_MS;
            self.step(conditions);
        }
    }

    fn step(&mut self, conditions: &Conditions) {
        let ledger = &mut self.ledger;
        flow(
            &mut ledger.inbound,
            &mut ledger.stock,
            self.intake,
            &mut self.intake_credit,
            TICK_MS,
        );
        self.start(conditions);
        progress(&mut self.groups, &mut self.ledger, conditions.power);
        let ledger = &mut self.ledger;
        flow(
            &mut ledger.ready,
            &mut ledger.delivered,
            self.output,
            &mut self.output_credit,
            TICK_MS,
        );
        self.tick += 1;
    }

    /// 本刻还能为这个组开几批（只看空闲台数、库存与出库空间）。
    fn fits(&self, group: &Group, outputs: &[(Res, u64)]) -> u64 {
        let mut n = group.devices() - group.busy().min(group.devices());
        for (res, k) in group.inputs() {
            let have = self.ledger.stock.get(&res).copied().unwrap_or(0);
            n = n.min(have / k.max(1));
        }
        for &(res, k) in outputs {
            let used = self.ledger.ready.get(&res).copied().unwrap_or(0)
                + self.ledger.reserved.get(&res).copied().unwrap_or(0);
            n = n.min(self.buffer.saturating_sub(used) / k.max(1));
        }
        n
    }

    /// 各组轮流开一批直到都开不了。整轮都够时成批处理，结果与逐批相同。
    fn start(&mut self, conditions: &Conditions) {
        let mut order: Vec<Open> = conditions
            .open
            .iter()
            .filter_map(|(id, outputs)| {
                let group = self.groups.get(id)?;
                let outputs = if outputs.is_empty() {
                    group.nominal_outputs()
                } else {
                    outputs.clone()
                };
                Some((*group.devices.first()?, id.clone(), outputs))
            })
            .collect();
        order.sort();
        let mut started = vec![0_u64; order.len()];
        loop {
            let mut any = false;
            let rounds = self.whole_rounds(&order);
            for (i, (_, id, outputs)) in order.iter().enumerate() {
                let n = if rounds > 0 {
                    rounds.min(self.fits(&self.groups[id], outputs))
                } else {
                    self.fits(&self.groups[id], outputs).min(1)
                };
                if n > 0 {
                    self.commit(id, outputs, n);
                    started[i] += n;
                    any = true;
                }
            }
            if !any {
                break;
            }
        }
    }

    /// 所有还能开工的组都能同时再开多少整轮。
    fn whole_rounds(&self, order: &[Open]) -> u64 {
        let mut need = BTreeMap::<Res, u64>::new();
        let mut space = BTreeMap::<Res, u64>::new();
        let mut rounds = u64::MAX;
        for (_, id, outputs) in order {
            let group = &self.groups[id];
            let own = self.fits(group, outputs);
            if own == 0 {
                continue;
            }
            rounds = rounds.min(own);
            for (res, k) in group.inputs() {
                *need.entry(res).or_default() += k;
            }
            for &(res, k) in outputs {
                *space.entry(res).or_default() += k;
            }
        }
        for (res, k) in need {
            let have = self.ledger.stock.get(&res).copied().unwrap_or(0);
            rounds = rounds.min(have / k.max(1));
        }
        for (res, k) in space {
            let used = self.ledger.ready.get(&res).copied().unwrap_or(0)
                + self.ledger.reserved.get(&res).copied().unwrap_or(0);
            rounds = rounds.min(self.buffer.saturating_sub(used) / k.max(1));
        }
        if rounds == u64::MAX {
            0
        } else {
            rounds
        }
    }

    fn commit(&mut self, id: &GroupId, outputs: &[(Res, u64)], n: u64) {
        let Some(group) = self.groups.get_mut(id) else {
            return;
        };
        for (res, k) in group.inputs().collect::<Vec<_>>() {
            take(&mut self.ledger.stock, res, k * n);
        }
        for &(res, k) in outputs {
            add(&mut self.ledger.reserved, res, k * n);
        }
        push(
            &mut group.running,
            Cohort {
                started: self.tick,
                progress_ms: 0,
                count: n,
                outputs: outputs.to_vec(),
            },
        );
    }
}
