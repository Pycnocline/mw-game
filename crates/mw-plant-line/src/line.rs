//! 一间厂房的整体推进。

use std::collections::{BTreeMap, BTreeSet};

use mw_machine::Recipe;

use crate::group::{DeviceKey, Group, GroupId};
use crate::ledger::{add, flow, take, Ledger, Port, Res, Stock};
use crate::progress::progress;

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
    /// 出料口外面堵着的货：留在待发里，不耽误别的货出门。
    pub held: BTreeSet<Res>,
    /// 在制批次每刻比平时多推进的毫秒数；用电按刻算，不随它变。
    pub extra_ms: u64,
}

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
    /// 每种产物的出库缓冲上限，按件；流体按 [`Res::per_piece`] 折算。
    pub buffer: u64,
    /// 厂内有工位组要用的料。产出这些料时直接进库存，不走出料口。
    pub(crate) consumed: BTreeSet<Res>,
    intake_credit: u64,
    output_credit: u64,
    remainder_ms: u64,
    pub(crate) tick: u64,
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

    /// 这个组开下一批最先缺的料；料够或没有这个组时为 `None`。
    pub fn short(&self, id: &GroupId) -> Option<Res> {
        let have = |res| self.ledger.stock.get(&res).copied().unwrap_or(0);
        let mut inputs = self.groups.get(id)?.inputs();
        inputs.find(|&(res, k)| have(res) < k).map(|(res, _)| res)
    }

    /// 厂里有设备在产这种料。
    pub fn makes(&self, res: Res) -> bool {
        let mut groups = self.groups.values();
        groups.any(|g| g.nominal_outputs().iter().any(|&(made, _)| made == res))
    }

    /// 交给入口。
    pub fn offer(&mut self, res: Res, n: u64) {
        add(&mut self.ledger.inbound, res, n);
    }

    /// 接过别处交来的实物：厂内有工位组要的进库存，其余等着出厂。
    pub fn absorb(&mut self, goods: Stock) {
        for (res, n) in goods {
            let to = match self.consumed.contains(&res) {
                true => &mut self.ledger.stock,
                false => &mut self.ledger.ready,
            };
            add(to, res, n);
        }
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
        self.consumed.extend(group.inputs().map(|(res, _)| res));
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
            self.release_unused();
        }
        true
    }

    /// 重算厂内还用得上的料；没有工位组再要的库存改从出料口送走。
    fn release_unused(&mut self) {
        let inputs = self.groups.values().flat_map(Group::inputs);
        let left: BTreeSet<Res> = inputs.map(|(res, _)| res).collect();
        for &res in self.consumed.difference(&left) {
            if let Some(n) = self.ledger.stock.remove(&res) {
                add(&mut self.ledger.ready, res, n);
            }
        }
        self.consumed = left;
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
            &BTreeSet::new(),
            &mut self.intake_credit,
            TICK_MS,
        );
        self.start(conditions);
        progress(
            &mut self.groups,
            &mut self.ledger,
            &self.consumed,
            conditions.power,
            TICK_MS + conditions.extra_ms,
        );
        let ledger = &mut self.ledger;
        flow(
            &mut ledger.ready,
            &mut ledger.delivered,
            self.output,
            &conditions.held,
            &mut self.output_credit,
            TICK_MS,
        );
        self.tick += 1;
    }
}
