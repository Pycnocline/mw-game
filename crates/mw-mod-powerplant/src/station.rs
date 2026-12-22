//! 控制台看的全厂总览：范围内每种设备几台在转、停着的为什么停、现在一共出多少电。

use crate::client::Plant;
use crate::kind::Kind;
use crate::site::PowerPlantSite;
use crate::status::{PlantStatus, Stall};
use mw_world::{BlockId, BlockPos};
use std::collections::BTreeMap;

/// 控制台方块。
pub const CONSOLE_BLOCK: &str = "base:control_console";
/// 控制台管得到的距离（格），各轴分开算，约六个区块。暂定值。
pub const STATION_RADIUS: i32 = 96;

/// 一种设备的合计。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StationKind {
    /// 种类。
    pub kind: Kind,
    /// 范围内的台数。
    pub total: u32,
    /// 正在运转的台数。
    pub running: u32,
    /// 停着的，按原因分组：原因、台数、其中一台的位置。
    pub idle: Vec<(Option<Stall>, u32, BlockPos)>,
}

/// 一座能从控制台停下的堆芯。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StationReactor {
    /// 编号，从 1 起，按位置排；不能碰的也占号，每个人看到的编号一样。
    pub number: u32,
    /// 控制器位置。
    pub pos: BlockPos,
    /// 现在的设定，单位与 [`PowerPlantSite::set_valve`] 相同；0 为停堆。
    pub setting: u64,
    /// 恢复时用的设定。
    pub normal: u64,
}

/// 控制台的总览。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StationView {
    /// 在运转的设备最近一秒的合计出力（单位/秒）。
    pub power: u64,
    /// 各种设备，按 [`crate::kind::ALL`] 的顺序，没有的不列。
    pub kinds: Vec<StationKind>,
    /// 大堆芯，按编号排。
    pub reactors: Vec<StationReactor>,
}

/// 出力计量：攒满一秒算一次平均。设备按拍出电，逐次读会来回跳。
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Meter {
    span_ms: u64,
    made_mu: u64,
    rate: u64,
}

impl Meter {
    /// 最近攒满的一秒里平均每秒的产出（单位）。
    pub(crate) fn rate(&self) -> u64 {
        self.rate
    }

    /// 记一段时间的产出（毫单位）。
    pub(crate) fn add(&mut self, dt_ms: u64, mu: u64) {
        self.span_ms = self.span_ms.saturating_add(dt_ms);
        self.made_mu = self.made_mu.saturating_add(mu);
        if self.span_ms >= 1_000 {
            // 毫单位每毫秒就是单位每秒。
            self.rate = self.made_mu / self.span_ms;
            (self.span_ms, self.made_mu) = (0, 0);
        }
    }
}

pub(crate) fn near(a: BlockPos, b: BlockPos) -> bool {
    let close = |p: i32, q: i32| p.abs_diff(q) <= STATION_RADIUS.unsigned_abs();
    close(a.x, b.x) && close(a.y, b.y) && close(a.z, b.z)
}

impl PowerPlantSite {
    /// 这个方块是不是控制台。
    pub fn is_console(&self, block: BlockId) -> bool {
        self.console == Some(block)
    }

    /// 这个方块是不是信息屏，亮着暗着都算。
    pub fn is_screen(&self, block: BlockId) -> bool {
        self.screens.is_screen(block)
    }

    /// 以 `console` 为中心的总览。`allowed` 回答这名玩家能不能碰那一座，不能的不列进来。
    /// 只数已载入的设备。
    pub fn station(&self, console: BlockPos, allowed: impl Fn(BlockPos) -> bool) -> StationView {
        let rows = self.plants.rows.read().unwrap_or_else(|e| e.into_inner());
        self.summary(&rows, &roster(&rows, console), allowed)
    }

    /// 信息屏上那台设备的总览；屏没有分到设备时是空的。编号和控制台上的一致。
    pub fn screen(&self, screen: BlockPos, allowed: impl Fn(BlockPos) -> bool) -> StationView {
        let rows = self.plants.rows.read().unwrap_or_else(|e| e.into_inner());
        let shown = self.screens.shown(screen, &rows);
        let Some((origin, shown)) = shown else {
            return StationView::default();
        };
        self.summary(&rows, &roster(&rows, origin), |p| p == shown && allowed(p))
    }

    fn summary(
        &self,
        rows: &BTreeMap<BlockPos, Plant>,
        roster: &[BlockPos],
        allowed: impl Fn(BlockPos) -> bool,
    ) -> StationView {
        let mut view = StationView::default();
        let mut kinds: BTreeMap<Kind, StationKind> = BTreeMap::new();
        let mut number = 0;
        for &pos in roster {
            let Some(plant) = rows.get(&pos) else {
                continue;
            };
            let valve = plant
                .device
                .valve_range()
                .filter(|_| plant.kind == Kind::Pool);
            number += u32::from(valve.is_some());
            if !allowed(pos) {
                continue;
            }
            let row = kinds.entry(plant.kind).or_insert(StationKind {
                kind: plant.kind,
                total: 0,
                running: 0,
                idle: Vec::new(),
            });
            row.total += 1;
            match plant.status(&self.plants.ids) {
                PlantStatus::Running => {
                    row.running += 1;
                    // 停了的不算：平均值要过一秒才归零，免得一边写停着一边还有出力。
                    view.power += plant.meter.rate;
                }
                PlantStatus::Idle(why) => match row.idle.iter_mut().find(|i| i.0 == why) {
                    Some(group) => group.1 += 1,
                    None => row.idle.push((why, 1, pos)),
                },
            }
            if let Some((setting, normal, _)) = valve {
                view.reactors.push(StationReactor {
                    number,
                    pos,
                    setting,
                    normal,
                });
            }
        }
        view.kinds = kinds.into_values().collect();
        view
    }
}

/// `center` 管得到的设备，大的在前：大堆芯、整机机组，再是其余种类；同类按位置排。
pub(crate) fn roster(rows: &BTreeMap<BlockPos, Plant>, center: BlockPos) -> Vec<BlockPos> {
    let rank = |k: Kind| match k {
        Kind::Pool => 0,
        Kind::GrandTurbine => 1,
        other => 2 + other.tag(),
    };
    let mut out: Vec<(u8, BlockPos)> = rows
        .iter()
        .filter(|(&p, _)| near(p, center))
        .map(|(&p, plant)| (rank(plant.kind), p))
        .collect();
    out.sort_unstable();
    out.into_iter().map(|(_, p)| p).collect()
}

#[cfg(test)]
mod tests {
    use super::Meter;

    #[test]
    fn the_meter_averages_over_a_whole_second() {
        let mut m = Meter::default();
        // 每 100 毫秒一拍，隔一拍出 400,000 毫单位：一秒 2,000,000 毫单位，即每秒 2,000 单位。
        for i in 0..10 {
            assert_eq!(m.rate, 0);
            m.add(100, if i % 2 == 0 { 400_000 } else { 0 });
        }
        assert_eq!(m.rate, 2_000);
        m.add(1_000, 0);
        assert_eq!(m.rate, 0);
    }
}
