//! 地表喷口、喷口集气罩、流体田探测器、便携流体罐与首块流体田奖杯。

/// 喷口喷出的流体（近、远、深外域）：卤水、地热水、深外域特有流体。
pub fn vent_fluid(id: &str) -> Option<&'static str> {
    match id {
        "base:surface_vent_near" => Some("brine"),
        "base:surface_vent_far" => Some("geothermal_water"),
        "base:surface_vent_deep" => Some("deep_region_fluid"),
        _ => None,
    }
}
/// 喷口是否致伤：不致伤。
pub const VENT_HURTS: bool = false;
/// 集气罩接出流体的周期：每 10 秒 1 份。
pub const CAP_PERIOD_MS: u64 = 10_000;
/// 集气罩是否计入流体田设备编号结算：不计。
pub const CAP_COUNTS_AS_DEVICE: bool = false;

/// 喷口产率固定不衰减：到 `now_ms` 为止集气罩累计接出的份数。
pub fn cap_units(since_ms: u64, now_ms: u64) -> u64 {
    now_ms.saturating_sub(since_ms) / CAP_PERIOD_MS
}

/// 探测范围（格）：一、二、三级为 48、96、160。
pub const fn probe_range(tier: u8) -> Option<u32> {
    match tier {
        1 => Some(48),
        2 => Some(96),
        3 => Some(160),
        _ => None,
    }
}

/// 探测器读数等级给出的内容。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reveal {
    /// 位置与种类。
    pub position_and_kind: bool,
    /// 储量比例。
    pub reserve_ratio: bool,
    /// 初始储量与基础产率。
    pub initial_and_rate: bool,
}

/// 一级只显示位置与种类，二级加储量比例，三级再加初始储量与基础产率。
pub const fn reveal(tier: u8) -> Reveal {
    Reveal {
        position_and_kind: tier >= 1,
        reserve_ratio: tier >= 2,
        initial_and_rate: tier >= 3,
    }
}

/// 场地到探测器的水平距离平方是否在范围内。
pub fn in_range(tier: u8, dist_sq: u64) -> bool {
    probe_range(tier).is_some_and(|r| dist_sq <= u64::from(r) * u64::from(r))
}

/// 便携流体罐容量（份）。
pub const CANISTER_CAPACITY: u32 = 100;

/// 往罐里灌 `amount` 份：返回实际灌入的份数，不超过剩余空间。
pub fn canister_fill(held: u32, amount: u32) -> u32 {
    amount.min(CANISTER_CAPACITY.saturating_sub(held))
}

/// 首块流体田奖杯：从流体田连续抽取满一个衰减周期。
pub fn first_pump_trophy(continuous_ms: u64, decay_period_ms: u64) -> bool {
    decay_period_ms > 0 && continuous_ms >= decay_period_ms
}
