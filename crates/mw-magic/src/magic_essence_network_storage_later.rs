//! 谐质存储网络（后续批）：谐质泵、导入口、导出口、析谐样板、便携终端与自动谐工作台。
//!
//! 数值只取登记册说明列（均为“提议”）：泵与导入、导出口每秒至多 20 谐；便携终端 64 格内可用、
//! 不耗能。整数运算、只看游戏毫秒；零头留到下次，相同输入在不同刷新频率下结果一致。

use crate::magic_essence_network_storage::{Amounts, Kind, Network};
use std::collections::BTreeMap;

/// 泵、导入口、导出口的每秒上限（谐）。
pub const PORT_PER_S: u32 = 20;
/// 便携终端的有效距离（格）。
pub const TERMINAL_RANGE: i64 = 64;
/// 便携终端耗能：不耗能。
pub const TERMINAL_ENERGY: u64 = 0;

/// 每秒 20 谐的限速计量：累计零头，用不完的额度不留存。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Meter {
    carry_milli: u64,
}

impl Meter {
    /// 经过 `dt_ms` 毫秒，想移动 `want` 谐，返回允许移动的量并记账。
    pub fn allow(&mut self, dt_ms: u32, want: u32) -> u32 {
        let budget = self.carry_milli + u64::from(dt_ms) * u64::from(PORT_PER_S);
        let moved = u32::try_from(budget / 1000).map_or(want, |w| w.min(want));
        self.carry_milli = (budget - u64::from(moved) * 1000).min(999);
        moved
    }
}

/// 谐质泵：装在管道上沿箭头方向推送，每秒至多 20 谐，不绕过逐段限速与满仓。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pump {
    meter: Meter,
}

impl Pump {
    /// 推送一步：受源端存量、目标空位与管道本段限额（`segment_room`）三者约束，返回推送量。
    pub fn push(&mut self, dt_ms: u32, source: u32, dest_free: u32, segment_room: u32) -> u32 {
        self.meter
            .allow(dt_ms, source.min(dest_free).min(segment_room))
    }
}

/// 导入口：按白名单把相邻谐罐的谐质抽进网络，罐里保留设定量，每秒至多 20 谐。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportPort {
    allow: Vec<Kind>,
    keep: BTreeMap<Kind, u32>,
    meter: Meter,
}

impl ImportPort {
    /// 用白名单建口；保留量默认 0。
    pub fn new(allow: &[Kind]) -> Self {
        Self {
            allow: allow.to_vec(),
            ..Self::default()
        }
    }

    /// 设置某种谐质在罐里的保留量。
    pub fn set_keep(&mut self, k: Kind, n: u32) {
        self.keep.insert(k, n);
    }

    /// 对相邻谐罐里的 `k` 抽一步入网，返回入网量；不在白名单或不超保留量则为 0。
    pub fn step(&mut self, net: &mut Network, k: Kind, tank: &mut u32, dt_ms: u32) -> u32 {
        if !self.allow.contains(&k) {
            return 0;
        }
        let spare = tank.saturating_sub(self.keep.get(&k).copied().unwrap_or(0));
        let want = self.meter.allow(dt_ms, spare);
        let moved = net.insert(k, want);
        *tank -= moved;
        moved
    }
}

/// 导出口：把网络里的谐质放进相邻谐罐直到目标量，每秒至多 20 谐。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExportPort {
    meter: Meter,
}

impl ExportPort {
    /// 对相邻谐罐里的 `k` 放一步：罐量不超过 `target` 与 `tank_cap`，返回放入量。
    pub fn step(
        &mut self,
        net: &mut Network,
        k: Kind,
        tank: &mut u32,
        target: u32,
        tank_cap: u32,
        dt_ms: u32,
    ) -> u32 {
        let room = target.min(tank_cap).saturating_sub(*tank);
        let want = self.meter.allow(dt_ms, room.min(net.available(k)));
        let moved = net.withdraw(k, want);
        *tank += moved;
        moved
    }
}

/// 析谐样板：记录对哪种物品析谐，以及一件物品析出的谐质。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtractPattern {
    /// 被析谐的废料物品标识。
    pub item: String,
    /// 每件析出的谐质，调用方按物品谐谱给出。
    pub yields: Amounts,
}

/// 网络缺某谐质时按样板对库存废料下单：返回要析谐的（物品，件数）与仍缺的量。
/// 按缺口种类顺序，每种取第一个能析出它且库存够的样板，件数向上取整；库存不够则尽量用完。
pub fn plan_extract(
    shortfall: &Amounts,
    patterns: &[ExtractPattern],
    scrap: &BTreeMap<String, u32>,
) -> (Vec<(String, u32)>, Amounts) {
    let mut left = scrap.clone();
    let mut orders: BTreeMap<String, u32> = BTreeMap::new();
    let mut still = Amounts::new();
    for (&k, &miss) in shortfall {
        let mut need = miss;
        for p in patterns {
            let per = p.yields.get(&k).copied().unwrap_or(0);
            let have = left.get(&p.item).copied().unwrap_or(0);
            if need == 0 || per == 0 || have == 0 {
                continue;
            }
            let n = need.div_ceil(per).min(have);
            *left.get_mut(&p.item).unwrap() -= n;
            *orders.entry(p.item.clone()).or_insert(0) += n;
            need = need.saturating_sub(n * per);
        }
        if need > 0 {
            still.insert(k, need);
        }
    }
    (orders.into_iter().collect(), still)
}

/// 便携终端：手持，64 格内可读存量、预览缺口并下单，不耗能。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PortableTerminal;

impl PortableTerminal {
    /// 玩家与存储网络的偏移（格）是否在 64 格内，按直线距离判断。
    pub fn in_range(dx: i64, dy: i64, dz: i64) -> bool {
        dx * dx + dy * dy + dz * dz <= TERMINAL_RANGE * TERMINAL_RANGE
    }

    /// 读存量：范围外读不到。
    pub fn stock(&self, net: &Network, k: Kind, in_range: bool) -> Option<u32> {
        in_range.then(|| net.stock(k))
    }

    /// 预览缺口：范围外为 `None`。
    pub fn preview(&self, net: &Network, need: &Amounts, in_range: bool) -> Option<Amounts> {
        in_range.then(|| net.shortfall(need))
    }

    /// 下单：范围外失败并返回 `None`，范围内同终端规则，成功 `Some(Ok)`，缺口 `Some(Err)`。
    pub fn order(
        &self,
        net: &mut Network,
        batch: u32,
        need: &Amounts,
        in_range: bool,
    ) -> Option<Result<(), Amounts>> {
        in_range.then(|| net.order(batch, need))
    }
}

/// 自动谐工作台一次尝试的结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BenchState {
    /// 已为样板预留一批谐质，可由供给口领取并合成。
    Ready,
    /// 缺项暂停，附缺口说明。
    Paused(Amounts),
}

/// 自动谐工作台：按样板的谐质需求向网络下单，缺项暂停并说明，补齐后下一次尝试即恢复。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutoBench {
    need: Amounts,
}

impl AutoBench {
    /// 按样板的谐质需求建台。
    pub fn new(need: Amounts) -> Self {
        Self { need }
    }

    /// 尝试为批次 `batch` 预留；缺项则什么都不预留并暂停（批次号重复时缺口为空）。
    pub fn try_batch(&self, net: &mut Network, batch: u32) -> BenchState {
        match net.order(batch, &self.need) {
            Ok(()) => BenchState::Ready,
            Err(miss) => BenchState::Paused(miss),
        }
    }
}
