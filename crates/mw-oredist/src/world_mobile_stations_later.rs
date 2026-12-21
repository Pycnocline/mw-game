//! 轨道站后期内容组（`world-mobile-stations-later`）：站体称重台估算、站务终端的命名与外观、
//! 停靠权限面板的三档名单、航行台读数、站窗质量与首座轨道站奖杯。
//!
//! 质量、推力与燃料沿用 [`crate::world_mobile_stations`]：站体方块每块 1 点质量，每个推进单元推力 10，
//! 总推力不低于质量的 1/50 才能起航，每航段燃料 ⌈质量 ÷ 20⌉。航段耗时说明列没有给出，本模块不含。
//! 全部整数运算，只依赖游戏时间与调用方给的账面数量。

use crate::world_mobile_stations::{can_depart, fuel_per_leg, mass, thrust, thrust_gap};

/// 站窗计入质量的点数：透光的站体方块，与站体方块相同每块 1 点。
pub const WINDOW_MASS: u64 = 1;
/// 站名最多容纳的字符数（暂定）。
pub const NAME_MAX_CHARS: usize = 32;

/// 称重台与航行台共用的整站读数。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Estimate {
    /// 整站质量。
    pub mass: u64,
    /// 总推力。
    pub thrust: u64,
    /// 起航还差多少推力，已够为 0。
    pub thrust_gap: u64,
    /// 每航段所需燃料。
    pub fuel_per_leg: u64,
    /// 推力是否够起航。
    pub can_depart: bool,
}

/// 整站质量：站体方块与站窗每块各 1 点。
pub fn station_mass(hull_blocks: u64, windows: u64) -> u64 {
    mass(hull_blocks).saturating_add(windows.saturating_mul(WINDOW_MASS))
}

/// 称重台：显示 `blocks` 个方块（按每块 1 点）的质量，用于动工前估算。
pub fn scale_reading(blocks: u64) -> u64 {
    mass(blocks)
}

/// 动工前估算：按已量得的质量和计划的推进单元数给出推力与燃料读数。
pub fn estimate(total_mass: u64, thrusters: u64) -> Estimate {
    Estimate {
        mass: total_mass,
        thrust: thrust(thrusters),
        thrust_gap: thrust_gap(thrusters, total_mass),
        fuel_per_leg: fuel_per_leg(total_mass),
        can_depart: can_depart(thrusters, total_mass),
    }
}

/// 航行台读数：在 [`estimate`] 之外加上现有燃料够走几个航段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NavReadout {
    /// 质量、推力、燃料读数。
    pub estimate: Estimate,
    /// 持有燃料。
    pub fuel: u64,
    /// 现有燃料可连续走的航段数；质量为 0 时为 0。
    pub legs_affordable: u64,
}

/// 生成航行台读数。
pub fn nav_readout(total_mass: u64, thrusters: u64, fuel: u64) -> NavReadout {
    let est = estimate(total_mass, thrusters);
    NavReadout {
        estimate: est,
        fuel,
        legs_affordable: fuel.checked_div(est.fuel_per_leg).unwrap_or(0),
    }
}

/// 谁能向轨道站发货或停靠。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// 所有人。
    Everyone,
    /// 仅名单内玩家与所有者。
    Listed,
    /// 仅所有者。
    OwnerOnly,
}

/// 站务终端与停靠权限面板共用的一份配置：名称、星图图标与颜色、权限与名单。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StationConfig {
    owner: u64,
    name: String,
    /// 星图图标编号。
    pub icon: u8,
    /// 星图颜色，0xRRGGBB。
    pub color: u32,
    /// 当前权限档。
    pub access: Access,
    list: Vec<u64>,
}

impl StationConfig {
    /// 新站默认只有所有者可停靠发货，名称为空。
    pub fn new(owner: u64) -> Self {
        Self {
            owner,
            name: String::new(),
            icon: 0,
            color: 0xFFFFFF,
            access: Access::OwnerOnly,
            list: Vec::new(),
        }
    }

    /// 站名，最多 [`NAME_MAX_CHARS`] 个字符。
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 命名；超长时拒绝并保持原名。
    pub fn set_name(&mut self, name: &str) -> bool {
        if name.chars().count() > NAME_MAX_CHARS {
            return false;
        }
        self.name = name.to_owned();
        true
    }

    /// 名单内玩家，按加入顺序。
    pub fn list(&self) -> &[u64] {
        &self.list
    }

    /// 加入名单，已在名单内返回 false。所有者无需入名单。
    pub fn allow(&mut self, player: u64) -> bool {
        if self.list.contains(&player) {
            return false;
        }
        self.list.push(player);
        true
    }

    /// 移出名单，不在名单内返回 false。
    pub fn revoke(&mut self, player: u64) -> bool {
        let before = self.list.len();
        self.list.retain(|p| *p != player);
        self.list.len() != before
    }

    /// `player` 能否向本站发货或停靠。所有者始终可以。
    pub fn permits(&self, player: u64) -> bool {
        player == self.owner
            || match self.access {
                Access::Everyone => true,
                Access::Listed => self.list.contains(&player),
                Access::OwnerOnly => false,
            }
    }
}

/// 首座轨道站奖杯：首次让轨道站完成一个航段时触发，只触发一次。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FirstStationTrophy {
    awarded: bool,
}

impl FirstStationTrophy {
    /// 一个航段完成（到达）时调用；首次返回 true。
    pub fn on_leg_completed(&mut self) -> bool {
        !std::mem::replace(&mut self.awarded, true)
    }

    /// 是否已授予。
    pub fn awarded(&self) -> bool {
        self.awarded
    }
}
