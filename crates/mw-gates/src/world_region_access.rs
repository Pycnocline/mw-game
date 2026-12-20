//! 世界与采掘 · 远行舱等级、往返燃料预览、货运线与在途账（#761）。
//!
//! 在 `access` 已有的通行检查、航段燃料和单次发射之上，补出：舱型与通行等级的对应、
//! 出发前的往返燃料预览、首次落点规则，以及按游戏毫秒推进的货运线。全部整数运算，
//! 每批货在任一时刻只归属在飞、停靠或已入库之一。
#![deny(missing_docs)]

use crate::access::{
    check_clearance, flight_fuel, landing, launch, AccessError, Capsule, Clearance, FuelCheck,
    Launcher,
};

/// 货舱载货份数的计档单位：每 100 份一档。
pub const CARGO_STEP: u32 = 100;

/// 远行舱物品后缀（`capsule_t2`..`capsule_t4`）对应的舱级 L：后缀减一，限 1 至 3。
pub fn ship_level_of_tier(tier: u8) -> Option<u8> {
    (2..=4).contains(&tier).then(|| tier - 1)
}

/// L 级远行舱要求的组件能级，即 L + 1。
pub fn required_energy_level(ship_level: u8) -> u8 {
    ship_level.saturating_add(1)
}

/// L 级远行舱的某项组件材料所产外域的通行等级，即 L − 1；零级舱不存在，返回 `None`。
pub fn specialty_source_level(ship_level: u8) -> Option<u8> {
    ship_level.checked_sub(1)
}

/// 区域通行等级：本土 0，近外域 1，远外域 2，深外域 3。其余区域名返回 `None`。
pub fn region_clearance(region: &str) -> Option<Clearance> {
    match region {
        "home" => Some(Clearance(0)),
        "near" => Some(Clearance(1)),
        "far" => Some(Clearance(2)),
        "deep" => Some(Clearance(3)),
        _ => None,
    }
}

/// 检查某舱级能否前往指定区域；不扣燃料。区域名未知返回 `None`。
pub fn try_travel(ship_level: u8, region: &str) -> Option<Result<(), AccessError>> {
    region_clearance(region).map(|c| check_clearance(ship_level, c))
}

/// 通行等级不足时给玩家的提示。
pub fn denial_text(err: AccessError) -> String {
    match err {
        AccessError::InsufficientClearance { need } => {
            format!("通行等级不足，需要 {need} 级远行舱")
        }
    }
}

/// 载货份数占用的档数：每 100 份一档，向上取整。
pub fn cargo_steps(cargo: u32) -> u32 {
    cargo.div_ceil(CARGO_STEP)
}

/// 订单预览：去程载货 `cargo`、返程空载的 `(去程, 返程)` 燃料。
pub fn round_trip_fuel(segments: u32, cargo: u32) -> (u64, u64) {
    (flight_fuel(segments, cargo), flight_fuel(segments, 0))
}

/// 出发前检查：库存燃料 `have` 能否完成往返。不足返程时仍可出发，由界面提示补给。
pub fn preview(have: u64, segments: u32, cargo: u32) -> FuelCheck {
    let (out, back) = round_trip_fuel(segments, cargo);
    crate::access::fuel_check(have, out, back)
}

/// 落点：首次前往区域固定落在默认着陆点；以后只接受已建造且被选中的信标。
pub fn landing_for_trip(
    visited_before: bool,
    default: u64,
    beacons: &[u64],
    selected: Option<u64>,
) -> u64 {
    landing(default, beacons, selected.filter(|_| visited_before))
}

/// 货运线推进到某时刻的结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// 截至该时刻已发射的货舱，按发射顺序。
    pub pods: Vec<Capsule>,
    /// 采掘点仍留在发射台的存货份数。
    pub stock: u64,
}

/// 采掘点每 `output_period_ms` 毫秒产出 1 份，从第 0 毫秒起算；发射台从第 0 毫秒起计时，
/// 到每个节拍边界发射 `min(存货, 舱容)`，空仓不发射。返回 `until_ms` 时刻（含）的状态。
/// 与推进步长无关，只由时间决定。产出周期为 0 时视为无产出。
pub fn run_line(l: &Launcher, segments: u32, output_period_ms: u64, until_ms: u64) -> Line {
    let produced = |t: u64| t.checked_div(output_period_ms).unwrap_or(0);
    let mut pods: Vec<Capsule> = Vec::new();
    let mut sent = 0u64;
    let mut cycle = 0u64;
    while let Some(depart) = cycle
        .checked_add(1)
        .and_then(|c| c.checked_mul(l.period_ms))
        .filter(|&d| l.period_ms > 0 && d <= until_ms)
    {
        let stock = u32::try_from(produced(depart) - sent).unwrap_or(u32::MAX);
        if let Some(c) = launch(l, cycle, stock, segments) {
            sent += u64::from(c.cargo);
            pods.push(c);
        }
        cycle += 1;
    }
    Line {
        stock: produced(until_ms) - sent,
        pods,
    }
}

/// 某时刻货舱账目：每份货只在其中一栏。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ledger {
    /// 已入库份数。
    pub delivered: u64,
    /// 仍在飞行（未到时刻）的份数。
    pub flying: u64,
    /// 已到但接收台仓满、停靠等待的份数。
    pub docked: u64,
}

impl Ledger {
    /// 在途总份数：飞行加停靠，订单显示的“在途”。
    pub fn in_transit(&self) -> u64 {
        self.flying + self.docked
    }
}

/// 按先到先入库结算：已到时刻的货舱依次入库，整舱放得下才入库，放不下的停靠，
/// 其后的货舱也不越过它。`free` 为接收台当前可用空间（份）。
pub fn settle(pods: &[Capsule], now_ms: u64, free: u64) -> Ledger {
    let mut order: Vec<&Capsule> = pods.iter().collect();
    order.sort_by_key(|c| (c.arrive_ms, c.depart_ms));
    let mut ledger = Ledger::default();
    let mut room = free;
    let mut blocked = false;
    for c in order {
        let cargo = u64::from(c.cargo);
        if c.arrive_ms > now_ms {
            ledger.flying += cargo;
        } else if !blocked && cargo <= room {
            room -= cargo;
            ledger.delivered += cargo;
        } else {
            blocked = true;
            ledger.docked += cargo;
        }
    }
    ledger
}
