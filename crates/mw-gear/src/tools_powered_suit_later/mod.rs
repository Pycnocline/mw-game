//! 动力服后期组：背包电池、电钻、推进背带、护盾胸甲的电量记账，电池给其他部件充电，
//! 急救注射器与急救药剂，电钻精准模式，悬停开关，状态面板。
//!
//! 全部为整数运算；时间只用调用方传入的整数秒或游戏毫秒，同样输入得到同样结果。
//! 三、四级电池与电钻的容量与速度、急救注射器的耗电与回血量、悬停高度限制，登记册没有给出，
//! 这里不写，由调用方以参数传入。

mod actions;

pub use actions::{
    add_vials, dig, shield_absorb, status_lines, thrust, Absorb, DrillMode, Medkit, MedkitError,
    PartStatus, SuitError, Thrust, ThrusterMode,
};

/// 二级背包电池容量。
pub const BATTERY_T2_CAPACITY: u32 = 100_000;
/// 二级背包电池每秒最多给身上其他部件充的电量。
pub const BATTERY_T2_CHARGE_PER_S: u32 = 200;
/// 二级电钻容量。
pub const DRILL_T2_CAPACITY: u32 = 40_000;
/// 二级电钻每次挖掘耗电。
pub const DRILL_T2_COST_PER_DIG: u32 = 50;
/// 二级电钻效率，用于 [`crate::break_time_ms`]。
pub const DRILL_T2_EFFICIENCY: u32 = 12;
/// 推进背带容量。
pub const THRUSTER_CAPACITY: u32 = 200_000;
/// 推进背带悬停与上升每秒耗电。
pub const THRUSTER_ASCEND_PER_S: u32 = 100;
/// 推进背带滑翔每秒耗电。
pub const THRUSTER_GLIDE_PER_S: u32 = 20;
/// 悬停开关（定高）每秒耗电：上升的一半。
pub const HOVER_LOCK_PER_S: u32 = THRUSTER_ASCEND_PER_S / 2;
/// 护盾胸甲容量。
pub const SHIELD_CAPACITY: u32 = 500_000;
/// 护盾每挡 1 点伤害耗电。
pub const SHIELD_COST_PER_DAMAGE: u32 = 200;
/// 急救注射器冷却：5 分钟（毫秒）。
pub const MEDKIT_COOLDOWN_MS: u64 = 300_000;
/// 背包内最多带的急救药剂数。
pub const VIAL_CAP: u32 = 3;

/// 动力服部件的槽位。三种电池同占 `Battery` 槽。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuitSlot {
    /// 背包电池槽（二、三、四级共用）。
    Battery,
    /// 电钻槽。
    Drill,
    /// 推进背带槽。
    Thruster,
    /// 护盾胸甲槽。
    ShieldChest,
}

/// 按物品标识查槽位；不是动力服部件返回 `None`。
pub fn slot_of(id: &str) -> Option<SuitSlot> {
    match id {
        "base:suit_battery_t2" | "base:suit_battery_t3" | "base:suit_battery_t4" => {
            Some(SuitSlot::Battery)
        }
        "base:suit_drill_t2" | "base:suit_drill_t3" | "base:suit_drill_t4" => Some(SuitSlot::Drill),
        "base:suit_thruster_t3" => Some(SuitSlot::Thruster),
        "base:suit_shield_chest_t4" => Some(SuitSlot::ShieldChest),
        _ => None,
    }
}

/// 一个部件的电量。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowerCell {
    /// 当前电量。
    pub charge: u32,
    /// 容量。
    pub capacity: u32,
}

impl PowerCell {
    /// 空电的部件。
    pub fn empty(capacity: u32) -> Self {
        PowerCell {
            charge: 0,
            capacity,
        }
    }

    /// 满电的部件。
    pub fn full(capacity: u32) -> Self {
        PowerCell {
            charge: capacity,
            capacity,
        }
    }

    /// 扣电：够才扣并返回 `true`，不够不动。
    pub fn draw(&mut self, amount: u32) -> bool {
        if self.charge < amount {
            return false;
        }
        self.charge -= amount;
        true
    }

    /// 充电：装不下的部分不收，返回实际收下的量。
    pub fn fill(&mut self, amount: u32) -> u32 {
        let room = self.capacity - self.charge;
        let taken = amount.min(room);
        self.charge += taken;
        taken
    }
}

/// 电池给身上其他部件充电：`secs` 秒内总量不超过 `rate_per_s * secs`，也不超过电池存量，
/// 按顺序先充先满。返回实际转移的总量。
pub fn distribute(
    source: &mut PowerCell,
    rate_per_s: u32,
    targets: &mut [PowerCell],
    secs: u32,
) -> u32 {
    let mut budget = (rate_per_s * secs).min(source.charge);
    let mut moved = 0;
    for t in targets.iter_mut() {
        if budget == 0 {
            break;
        }
        let n = t.fill(budget);
        budget -= n;
        moved += n;
    }
    source.charge -= moved;
    moved
}
