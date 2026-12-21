//! 区域通行后期内容组（world-region-access-later）：区域星图面板条目、整舱装配的缺件提示、
//! 加注机缺料提示、货舱装卸提示、着陆旗、探索车合成与补给垫、远行控制台预览、
//! 货运发射台燃料口。通行与燃料沿用 `access` 与 `world_region_access`。
use crate::world_region_access::{preview, region_clearance};
use crate::{AccessError, Clearance, FuelCheck};

/// 远行舱的四类组件。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    /// 壳体。
    Hull,
    /// 核心。
    Core,
    /// 燃料仓。
    FuelTank,
    /// 货舱。
    Hold,
}

/// 装配台的逐项检查结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gap {
    /// 缺这一件。
    Missing(Part),
    /// 有但能级差：`need` 为要求的能级，`have` 为现有能级。
    TooLow {
        /// 出问题的组件。
        part: Part,
        /// 要求的能级。
        need: u8,
        /// 现有能级。
        have: u8,
    },
}

/// 装配整舱：`parts` 按壳体、核心、燃料仓、货舱顺序给出各件能级（`None` 为缺件），
/// `need` 为舱级所需能级。返回逐项缺口，空表示可以装配。
pub fn assembly_gaps(parts: [Option<u8>; 4], need: u8) -> Vec<Gap> {
    const ORDER: [Part; 4] = [Part::Hull, Part::Core, Part::FuelTank, Part::Hold];
    ORDER
        .iter()
        .zip(parts)
        .filter_map(|(&part, lv)| match lv {
            None => Some(Gap::Missing(part)),
            Some(have) if have < need => Some(Gap::TooLow { part, need, have }),
            _ => None,
        })
        .collect()
}

/// 加注机缺料提示：需要燃料 `fuel_need`、氧化剂 `ox_need`，管道里有 `fuel_have`、`ox_have`；
/// 返回 (缺燃料, 缺氧化剂)，两者都为 0 才能出发。
pub fn fueling_shortfall(fuel_need: u64, fuel_have: u64, ox_need: u64, ox_have: u64) -> (u64, u64) {
    (
        fuel_need.saturating_sub(fuel_have),
        ox_need.saturating_sub(ox_have),
    )
}

/// 货舱装卸的界面提示。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldNotice {
    /// 舱已满，装不进。
    Full,
    /// 舱是空的，没有可卸。
    Empty,
    /// 没有目标：卸载机后面没有接收端。
    NoTarget,
}

/// 装载：返回实际装入份数，舱满时给 `Full` 提示。`room` 为舱内空位。
pub fn load_cargo(offered: u32, room: u32) -> (u32, Option<HoldNotice>) {
    let n = offered.min(room);
    (n, (room == 0 && offered > 0).then_some(HoldNotice::Full))
}

/// 卸载：返回实际卸出份数；`target_free` 为接收端空位，`None` 表示没有目标。
pub fn unload_cargo(in_hold: u32, target_free: Option<u32>) -> (u32, Option<HoldNotice>) {
    match target_free {
        None => (0, Some(HoldNotice::NoTarget)),
        _ if in_hold == 0 => (0, Some(HoldNotice::Empty)),
        Some(free) => (in_hold.min(free), None),
    }
}

/// 区域星图面板的一行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegionRow {
    /// 区域名。
    pub region: String,
    /// 通行等级。
    pub clearance: Clearance,
    /// 航段数。
    pub segments: u32,
    /// 勘测进度（已勘测矿床数）。
    pub surveyed: u32,
}

/// 区域星图选中目的区域：区域未知返回 `None`，已知则给出写入远行控制台的行。
pub fn select_region(region: &str, segments: u32, surveyed: u32) -> Option<RegionRow> {
    Some(RegionRow {
        region: region.to_owned(),
        clearance: region_clearance(region)?,
        segments,
        surveyed,
    })
}

/// 着陆旗：首次抵达某区域时才立旗，之后不再重复。
pub const fn plant_flag(visited_before: bool) -> bool {
    !visited_before
}

/// 首次远行奖杯：抵达任意外域（通行等级 ≥ 1）并平安返回。
pub fn first_trip_trophy(destination: Clearance, returned_safe: bool) -> bool {
    destination.0 >= 1 && returned_safe
}

/// 勘测进度面板：下一级舱图纸还差几处；已达标返回 0。
pub const fn blueprint_gap(surveyed: u32, required: u32) -> u32 {
    required.saturating_sub(surveyed)
}

/// 探索车的车型档位由底盘决定；整车要底盘、轮组、货箱三件齐全。
pub fn assemble_rover(chassis_tier: Option<u8>, wheel: bool, cargo_box: bool) -> Option<u8> {
    chassis_tier.filter(|t| wheel && cargo_box && (2..=3).contains(t))
}

/// 补给垫：补给不足时车辆照常停放，不会被困。返回 (实际补入, 是否仍可停放)。
pub fn refuel(stock: u64, wanted: u64) -> (u64, bool) {
    (stock.min(wanted), true)
}

/// 远行控制台出发前预览：去程载货 `cargo`、库存燃料 `have`；通行等级不足时返回错误。
pub fn console_preview(
    ship_level: u8,
    region: &str,
    segments: u32,
    cargo: u32,
    have: u64,
) -> Option<Result<FuelCheck, AccessError>> {
    let c = region_clearance(region)?;
    Some(crate::check_clearance(ship_level, c).map(|()| preview(have, segments, cargo)))
}

/// 货运发射台燃料口：缺燃料时该批货物不发射，返回缺口；够则 `None`。
pub fn cargo_port_missing(need: u64, have: u64) -> Option<u64> {
    need.checked_sub(have).filter(|&m| m > 0)
}
