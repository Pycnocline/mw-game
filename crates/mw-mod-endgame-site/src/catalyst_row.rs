//! 一座成形催化熔炉的运转：分别从物品口与催化液口取料，做完把合金与残液送到各自的出口。

use crate::catalyst_smelts::CATALYST_SMELTS;
use crate::star_forge_port::Port as Hatch;
use mw_endgame::catalyst::Forge;
use mw_endgame_grid::CatalystUnit;
use mw_power::{Port, Power, PowerClient};

/// 料口不够任何一种时按这种报缺料。
pub(crate) const PLAIN: u8 = 1;
/// 加工功率，单位每秒（暂定）。
pub const CATALYST_POWER: Power = 1_000;
/// 口在数组里的序号。
pub(crate) const ITEM_IN: usize = 0;
pub(crate) const ITEM_OUT: usize = 1;
pub(crate) const FLUID_IN: usize = 2;
pub(crate) const RESIDUE_OUT: usize = 3;

/// 一种炼法换成宿主编号后的样子。
#[derive(Clone)]
struct Resolved {
    inputs: Vec<(u32, u32)>,
    output: (u32, u32),
    fluid: u32,
    residue: u32,
    coil: u8,
}

/// 宿主编号；缺任一项的炼法不开工。
#[derive(Clone, Default)]
pub struct CatalystIds {
    /// 与 [`CATALYST_SMELTS`] 同序。
    smelts: Vec<Option<Resolved>>,
}

impl CatalystIds {
    /// 把稳定键换成宿主里的编号。
    pub fn resolve(
        item: impl Fn(&str) -> Option<u32>,
        fluid: impl Fn(&str) -> Option<u32>,
    ) -> Self {
        let one = |s: &crate::catalyst_smelts::CatalystSmelt| {
            let inputs = s.inputs.iter().map(|&(k, n)| Some((item(k)?, n)));
            Some(Resolved {
                inputs: inputs.collect::<Option<_>>()?,
                output: (item(s.output.0)?, s.output.1),
                fluid: fluid(s.fluids[0])?,
                residue: fluid(s.fluids[1])?,
                coil: s.coil,
            })
        };
        Self {
            smelts: CATALYST_SMELTS.iter().map(one).collect(),
        }
    }

    fn get(&self, i: u8) -> Option<&Resolved> {
        self.smelts.get(usize::from(i))?.as_ref()
    }
}

/// 没开工的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalystWait {
    /// 物品口里锭料不够一批。
    Items,
    /// 催化液口不够 1,000 毫升。
    Catalyst,
    /// 残液出口放不下这一批的残液。
    ResidueFull,
    /// 合金还没从出口搬空。
    OutputFull,
}

/// 一座成形熔炉。
pub(crate) struct Row {
    pub unit: CatalystUnit,
    pub hatches: [Hatch; 4],
    /// 能量口的电网下标与端口。
    pub index: Option<usize>,
    pub port: Option<Port>,
    /// 已经结算过产物的批数。
    pub settled: u32,
    /// 做好了还放不进出口的合金。
    pub owed: u32,
    /// 在炼（或上一批炼）的是哪种，[`CATALYST_SMELTS`] 里的下标。
    pub smelt: u8,
    /// 成形结构里的线圈档位。
    pub coil: u8,
    pub wait: Option<CatalystWait>,
}

/// 一台新单元。
pub(crate) fn new_unit(tier: u8) -> CatalystUnit {
    let port = Port {
        node: 0,
        tier,
        width: 1,
        seq: 0,
    };
    CatalystUnit::new(port, Forge::new(1, 0, 0, 4_000), CATALYST_POWER)
}

impl Row {
    pub fn new(tier: u8) -> Self {
        Self {
            unit: new_unit(tier),
            hatches: Default::default(),
            index: None,
            port: None,
            settled: 0,
            owed: 0,
            smelt: PLAIN,
            coil: 6,
            wait: None,
        }
    }

    /// 把单元走到 `now`，搬出产物与残液，空闲且备齐时开下一批。
    pub fn service(&mut self, now: u64, ids: &CatalystIds) {
        self.unit.step(now, &[]);
        let done = self.unit.forge().done;
        if let Some(smelt) = ids.get(self.smelt) {
            let (item, count) = smelt.output;
            self.owed += (done - self.settled) * count;
            self.settled = done;
            if self.owed > 0 {
                let owed = self.owed;
                let put = self.hatches[ITEM_OUT].with(|m| m.output.insert(item, owed));
                self.owed -= put.unwrap_or(0);
            }
            let ml = self.unit.forge().residue_ml;
            let moved = self.hatches[RESIDUE_OUT].pour(smelt.residue, ml);
            self.unit.take_residue(moved);
        }
        self.wait = None;
        // 汇聚度拉满时可以同时做两批，有空位就接着备料。
        while self.unit.forge().in_flight() < self.slots() {
            self.wait = self.feed(ids);
            if self.wait.is_some() {
                break;
            }
        }
    }

    fn slots(&self) -> usize {
        let p = self.unit.next_mode().permille();
        (1_000 + p) as usize / 1_000
    }

    /// 料口里够哪种就炼哪种；炉里、出口都清空了才换。
    fn pick(&mut self, ids: &CatalystIds) {
        let busy = self.unit.forge().in_flight() > 0 || self.unit.forge().residue_ml > 0;
        if busy || self.owed > 0 {
            return;
        }
        let coil = self.coil;
        let ready = (0..CATALYST_SMELTS.len() as u8)
            .find(|&i| ids.get(i).is_some_and(|s| s.coil <= coil && self.holds(s)));
        self.smelt = ready.unwrap_or(PLAIN);
    }

    fn holds(&self, s: &Resolved) -> bool {
        let held =
            self.hatches[ITEM_IN].with(|m| s.inputs.iter().all(|&(i, n)| m.input.count(i) >= n));
        held == Some(true)
    }

    /// 备料开工；开不了时返回缺口，一样料都不扣。
    fn feed(&mut self, ids: &CatalystIds) -> Option<CatalystWait> {
        self.pick(ids);
        let smelt = ids.get(self.smelt)?;
        if self.owed > 0 {
            return Some(CatalystWait::OutputFull);
        }
        // 拆低了线圈就不再开这种。
        if smelt.coil > self.coil || !self.holds(smelt) {
            return Some(CatalystWait::Items);
        }
        let (fluid, residue) = (smelt.fluid, smelt.residue);
        let mode = self.unit.next_mode();
        // 一批不超过 1,000 毫升。
        let cost = mode.cost_ml() as u32;
        if !self.hatches[FLUID_IN].holds_batch(fluid, cost) {
            return Some(CatalystWait::Catalyst);
        }
        let room = self.hatches[RESIDUE_OUT].with(|m| {
            m.tanks_out
                .iter()
                .map(|t| {
                    let t = t.read().unwrap_or_else(|e| e.into_inner());
                    let ours = t.contents().is_none_or(|(f, _)| f == residue);
                    if ours {
                        u64::from(t.space())
                    } else {
                        0
                    }
                })
                .sum::<u64>()
        });
        let batches = self.unit.forge().in_flight() as u64 + 1;
        if self.unit.forge().residue_ml > 0 || room.unwrap_or(0) < mode.residue_ml() * batches {
            return Some(CatalystWait::ResidueFull);
        }
        self.hatches[ITEM_IN].with(|m| {
            for &(i, n) in &smelt.inputs {
                m.input.extract(i, n);
            }
        });
        let drawn = self.hatches[FLUID_IN].draw_batches(fluid, cost, 1);
        self.unit.add_catalyst(u64::from(drawn * cost));
        self.unit.order(1);
        None
    }
}
