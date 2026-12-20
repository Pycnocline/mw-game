//! 轨道站内容组（`world-mobile-stations`）：质量与推力、起航条件、航段燃料、
//! 往返梭燃料、对接口的货物归属。
//!
//! 质量只计站体方块（每块 1 点）；每个推进单元推力 10，总推力不低于质量的 1/50 才能起航；
//! 每航段燃料为 ⌈质量 ÷ 20⌉。全部整数运算，只依赖游戏时间。

/// 每个推进单元的推力。
pub const THRUST_PER_UNIT: u64 = 10;
/// 起航所需推力占质量的分母：推力 ≥ 质量 ÷ 50。
pub const THRUST_DIVISOR: u64 = 50;
/// 每航段燃料的质量分母：⌈质量 ÷ 20⌉。
pub const FUEL_DIVISOR: u64 = 20;
/// 往返梭的单程燃料。
pub const SHUTTLE_ONE_WAY_FUEL: u64 = 20;

/// 推进单元方块 id，只有能级 5、6、7 三档。
pub fn thruster_block_id(tier: u8) -> Option<&'static str> {
    match tier {
        5 => Some("base:station_thruster_t5"),
        6 => Some("base:station_thruster_t6"),
        7 => Some("base:station_thruster_t7"),
        _ => None,
    }
}

/// 站体质量：每块站体方块 1 点。
pub fn mass(hull_blocks: u64) -> u64 {
    hull_blocks
}

/// `thrusters` 个推进单元的总推力。
pub fn thrust(thrusters: u64) -> u64 {
    thrusters.saturating_mul(THRUST_PER_UNIT)
}

/// 起航所需的最小推力：⌈质量 ÷ 50⌉。
pub fn thrust_needed(mass: u64) -> u64 {
    mass.div_ceil(THRUST_DIVISOR)
}

/// 推力读数：还差多少推力才能起航，已够则为 0。
pub fn thrust_gap(thrusters: u64, mass: u64) -> u64 {
    thrust_needed(mass).saturating_sub(thrust(thrusters))
}

/// 总推力不低于质量的 1/50 时可以起航。
pub fn can_depart(thrusters: u64, mass: u64) -> bool {
    thrust_gap(thrusters, mass) == 0
}

/// 每航段所需燃料：⌈质量 ÷ 20⌉。
pub fn fuel_per_leg(mass: u64) -> u64 {
    mass.div_ceil(FUEL_DIVISOR)
}

/// 往返梭走 `one_way_trips` 个单程所需的燃料。
pub fn shuttle_fuel(one_way_trips: u64) -> u64 {
    one_way_trips.saturating_mul(SHUTTLE_ONE_WAY_FUEL)
}

/// 起航被拒绝的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DepartError {
    /// 已在航行中。
    Sailing,
    /// 推力不足，还差 `gap`。
    Thrust {
        /// 还差的推力。
        gap: u64,
    },
    /// 燃料不足，本航段需要 `need`，持有 `have`。
    Fuel {
        /// 本航段所需燃料。
        need: u64,
        /// 当前持有燃料。
        have: u64,
    },
}

/// 一座轨道站的航行与货物账。每件货只属于“已交付”或“在途”之一。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Station {
    mass: u64,
    thrusters: u64,
    fuel: u64,
    sailing: bool,
    delivered: u64,
    in_transit: u64,
}

impl Station {
    /// 以站体方块数、推进单元数与燃料建站，处于停靠状态。
    pub fn new(hull_blocks: u64, thrusters: u64, fuel: u64) -> Self {
        Self {
            mass: mass(hull_blocks),
            thrusters,
            fuel,
            sailing: false,
            delivered: 0,
            in_transit: 0,
        }
    }

    /// 起航一个航段：先查推力再查燃料，通过则扣燃料并转入航行。
    pub fn depart(&mut self) -> Result<(), DepartError> {
        if self.sailing {
            return Err(DepartError::Sailing);
        }
        let gap = thrust_gap(self.thrusters, self.mass);
        if gap > 0 {
            return Err(DepartError::Thrust { gap });
        }
        let need = fuel_per_leg(self.mass);
        if self.fuel < need {
            return Err(DepartError::Fuel {
                need,
                have: self.fuel,
            });
        }
        self.fuel -= need;
        self.sailing = true;
        Ok(())
    }

    /// 到达：在途货物转为已交付，恢复停靠。
    pub fn arrive(&mut self) {
        if self.sailing {
            self.sailing = false;
            self.delivered += self.in_transit;
            self.in_transit = 0;
        }
    }

    /// 对接口收到 `n` 件货：停靠时直接交付，航行中计为在途。
    pub fn receive(&mut self, n: u64) {
        if self.sailing {
            self.in_transit += n;
        } else {
            self.delivered += n;
        }
    }

    /// 已交付的货物数。
    pub fn delivered(&self) -> u64 {
        self.delivered
    }

    /// 在途的货物数。
    pub fn in_transit(&self) -> u64 {
        self.in_transit
    }

    /// 剩余燃料。
    pub fn fuel(&self) -> u64 {
        self.fuel
    }

    /// 是否在航行中。
    pub fn sailing(&self) -> bool {
        self.sailing
    }
}
