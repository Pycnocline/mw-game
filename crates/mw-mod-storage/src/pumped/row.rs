//! 一座站的账：水库（规则库 `Station`）与两侧尚未结算的电。

use mw_gridstore::{HeadPolicy, Station, Unit, PUMP_T2, TURBINE_T2};
use mw_world::BlockPos;

/// 窗口里显示的蓄能站读数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PumpedReadout {
    /// 结构是否成形；不成形时暂停抽水与发电。
    pub formed: bool,
    /// 上水库水源格数。
    pub water: u64,
    /// 水头，格。
    pub head: u32,
    /// 现有储能，单位。
    pub stored_units: u64,
    /// 储能上限，单位。
    pub max_units: u64,
    /// 往返效率，千分比；缺抽水或发电机组时为 0。
    pub round_trip_permille: u64,
}

/// 一个入网的机组。
#[derive(Clone, Copy)]
pub(super) struct Outlet {
    pub pos: BlockPos,
    pub unit: Unit,
    /// 抽水机组是储能编号，水轮机组是电源编号。
    pub index: usize,
}

#[derive(Clone)]
pub(super) struct Row {
    pub station: Station,
    pub water: u64,
    pub head: u32,
    /// 已从电网收下、还没折成水的电（毫单位）。
    pub inbox: u64,
    /// 已从水里折出、还没交给电网的电（毫单位）。
    pub outbox: u64,
    pub pumps: Vec<Outlet>,
    pub turbines: Vec<Outlet>,
}

/// 用 `unit` 把 `mu` 毫单位的电抽成水，返回装不下的部分。
pub(super) fn pump(station: &mut Station, unit: Unit, mu: u64) -> u64 {
    station.set_units(&[unit]);
    // 抽水功率按 1 单位/秒推进 `mu` 毫秒，恰好吃进 `mu` 毫单位。
    mu - station.advance(mu, 1, 0).drawn_mu.min(mu)
}

/// 用 `unit` 放水发出至多 `mu` 毫单位的电。
pub(super) fn drain(station: &mut Station, unit: Unit, mu: u64) -> u64 {
    station.set_units(&[unit]);
    station.advance(mu, 0, 1).delivered_mu
}

impl Row {
    pub fn new(water: u64, head: u32) -> Self {
        Self {
            station: Station::new(water, head, HeadPolicy::BookKeep),
            water,
            head,
            inbox: 0,
            outbox: 0,
            pumps: Vec::new(),
            turbines: Vec::new(),
        }
    }

    pub fn formed(&self) -> bool {
        !self.pumps.is_empty() || !self.turbines.is_empty()
    }

    /// 水库尺寸变了：按记账的储能重建，超出新上限的部分随水流走。
    pub fn resize(&mut self, water: u64, head: u32) {
        if (self.water, self.head) == (water, head) {
            return;
        }
        let held = self.station.stored_mu();
        self.station = Station::new(water, head, HeadPolicy::BookKeep);
        // 向上取整，让重建后的读数与原来一致（误差不足一毫单位）。
        let mu = (u128::from(held) * 100).div_ceil(u128::from(PUMP_T2.efficiency_pct));
        pump(
            &mut self.station,
            PUMP_T2,
            u64::try_from(mu).unwrap_or(u64::MAX),
        );
        (self.water, self.head) = (water, head);
    }

    /// 读数把进水缓冲 `intake` 与出水缓冲 `buffered` 都算回水库，不改状态。
    pub fn readout(&self, intake: u64, buffered: u64) -> PumpedReadout {
        let mut preview = self.station.clone();
        if let Some(p) = self.pumps.first() {
            pump(&mut preview, p.unit, intake + self.inbox);
        }
        let best = |list: &[Outlet]| list.iter().map(|o| o.unit.efficiency_pct).max();
        let turbine = best(&self.turbines);
        // 机组拆掉后出水缓冲还记在账上，按二级水轮机组的效率折回。
        let e = turbine.unwrap_or(TURBINE_T2.efficiency_pct);
        let held = (u128::from(buffered + self.outbox) * 100).div_ceil(u128::from(e));
        let stored = u128::from(preview.stored_mu()) + held;
        let max_units = preview.max_units();
        PumpedReadout {
            formed: self.formed(),
            water: self.water,
            head: self.head,
            stored_units: u64::try_from(stored / 1000)
                .unwrap_or(u64::MAX)
                .min(max_units),
            max_units,
            round_trip_permille: best(&self.pumps).unwrap_or(0) * turbine.unwrap_or(0) / 10,
        }
    }
}
