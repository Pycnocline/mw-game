//! 设备组件规则：机壳定能级，控制板定工位，驱动件定超频，流体件定流体口档位。
//!
//! 纯整数逻辑，不读世界也不读时钟。降额规则：任一组件比设备能级低一级时仍可
//! 装配，但只有 1 个工位且不能超频；低两级不能装配。

use crate::types::{TermStatus, MAX_TIER};

/// 控制板高出设备能级时最多追加的工位数。
pub const MAX_EXTRA_STATIONS: u32 = 2;

/// 参与装配的组件种类，用于指出拖后腿的一项。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Component {
    /// 机壳，决定设备能级。
    Hull,
    /// 控制板，决定并行工位。
    Board,
    /// 驱动件，决定超频档是否解锁。
    Drive,
    /// 流体件，决定流体口档位。
    Fluid,
}

/// 一台设备装入的各组件能级；设备不用的组件填 `None`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assembly {
    /// 机壳能级，同时是设备能级。
    pub hull: u8,
    /// 控制板能级。
    pub board: u8,
    /// 驱动件能级。
    pub drive: Option<u8>,
    /// 流体件能级。
    pub fluid: Option<u8>,
}

/// 装配失败原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssembleError {
    /// 某个组件的能级超出 `0..=MAX_TIER`。
    TierOutOfRange(Component),
    /// 某个组件比设备能级低至少两级。
    TooLow(Component),
}

/// 装配后的设备能力。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capability {
    /// 设备能级，等于机壳能级。
    pub device_tier: u8,
    /// 可接受的供电等级上限，等于设备能级。
    pub max_supply_tier: u8,
    /// 并行工位数。
    pub stations: u32,
    /// 是否解锁超频档。
    pub overclock: bool,
    /// 流体口档位，设备没有流体件时为 `None`。
    pub fluid_tier: Option<u8>,
    /// 拖后腿的组件，空表示满额。
    pub derated: Vec<Component>,
}

fn check(c: Component, tier: u8) -> Result<(), AssembleError> {
    if tier > MAX_TIER {
        Err(AssembleError::TierOutOfRange(c))
    } else {
        Ok(())
    }
}

/// 按 `base_stations`（设备表给出的基础工位）计算装配后的能力。
pub fn assemble(a: &Assembly, base_stations: u32) -> Result<Capability, AssembleError> {
    check(Component::Hull, a.hull)?;
    let parts = [
        (Component::Board, Some(a.board)),
        (Component::Drive, a.drive),
        (Component::Fluid, a.fluid),
    ];
    let mut derated = Vec::new();
    for (c, tier) in parts {
        let Some(t) = tier else { continue };
        check(c, t)?;
        if t + 1 < a.hull {
            return Err(AssembleError::TooLow(c));
        }
        if t < a.hull {
            derated.push(c);
        }
    }
    let full = derated.is_empty();
    let extra = u32::from(a.board.saturating_sub(a.hull)).min(MAX_EXTRA_STATIONS);
    Ok(Capability {
        device_tier: a.hull,
        max_supply_tier: a.hull,
        stations: if full { base_stations + extra } else { 1 },
        overclock: full && a.drive.is_some_and(|d| d > a.hull),
        fluid_tier: a.fluid,
        derated,
    })
}

/// 机壳能级 `hull` 的设备面对 `segment_tier` 级线路时的端口状态：高于上限即过压。
pub fn supply_status(hull: u8, segment_tier: u8) -> TermStatus {
    if segment_tier > hull {
        TermStatus::Overvoltage
    } else {
        TermStatus::Ok
    }
}
