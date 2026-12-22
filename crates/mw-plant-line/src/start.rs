//! 每刻开头：各工位组轮流开工，领料并预留出库空间。

use std::collections::BTreeMap;

use crate::group::{Cohort, DeviceKey, Group, GroupId};
use crate::ledger::{add, take, Res, Stock};
use crate::line::{Conditions, Line};
use crate::progress::push;

/// 本刻可开工的组：最小设备坐标、组身份、单批产出。
type Open = (DeviceKey, GroupId, Vec<(Res, u64)>);

impl Line {
    /// 一种货的缓冲上限。
    fn limit(&self, res: Res) -> u64 {
        self.buffer.saturating_mul(res.per_piece())
    }

    /// 这批产物里有厂内自用的料，而库存已经堆到上限。
    fn glut(&self, outputs: &[(Res, u64)]) -> bool {
        let full = |res| {
            self.ledger
                .stock
                .get(res)
                .is_some_and(|&n| n >= self.limit(*res))
        };
        outputs
            .iter()
            .any(|(res, _)| self.consumed.contains(res) && full(res))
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
            n = n.min(self.limit(res).saturating_sub(used) / k.max(1));
        }
        n
    }

    /// 这个组的产物里最先没处放的那种；都放得下或没有这个组时为 `None`。
    pub fn blocked(&self, id: &GroupId) -> Option<Res> {
        let count = |stock: &Stock, res| stock.get(&res).copied().unwrap_or(0);
        let mut outputs = self.groups.get(id)?.nominal_outputs().into_iter();
        let full = |&(res, k): &(Res, u64)| {
            let waiting = count(&self.ledger.ready, res) + count(&self.ledger.reserved, res);
            let glut = self.glut(&[(res, k)]);
            glut || waiting + k > self.limit(res)
        };
        outputs.find(full).map(|(res, _)| res)
    }

    /// 各组轮流开一批直到都开不了。整轮都够时成批处理，结果与逐批相同。
    pub(crate) fn start(&mut self, conditions: &Conditions) {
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
                // 只在每刻开头看一次，本刻内各组的先后不影响结果。
                if self.glut(&outputs) {
                    return None;
                }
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
            rounds = rounds.min(self.limit(res).saturating_sub(used) / k.max(1));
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
