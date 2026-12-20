//! 大型汽轮机内容组：叶轮登记 id 查表、进汽阀设定范围与冷凝水换算。
//!
//! 汽轮机本体沿用 `turbine::Turbine`；这里只提供登记 id 到预设的映射，
//! 以及进汽阀、进汽口、冷凝水出口三个功能方块的整数规则。

use crate::{Ml, Rotor, Turbine, ROTORS};

/// 进汽阀的登记 id。
pub const STEAM_VALVE_ID: &str = "base:steam_valve_t3";
/// 进汽阀设定上限相对最佳流量 F 的千分比：1.5F。
pub const VALVE_MAX_PERMILLE: u64 = 1_500;
/// 进汽阀默认设定相对 F 的千分比：F。
pub const VALVE_DEFAULT_PERMILLE: u64 = 1_000;
/// 冷凝水出口每进汽 10 毫升排出的水毫升数。
pub const WATER_PER_10_ML_STEAM: u64 = 9;

/// 叶轮物品登记 id 与其能级，按能级升序，与 `ROTORS` 同序。
pub const ROTOR_IDS: [(&str, u8); 4] = [
    ("base:turbine_rotor_iron", 2),
    ("base:turbine_rotor_steel", 3),
    ("base:turbine_rotor_titanium", 4),
    ("base:turbine_rotor_refractory", 5),
];

/// 按叶轮物品 id 查预设叶轮。
pub fn rotor_for(id: &str) -> Option<&'static Rotor> {
    let i = ROTOR_IDS.iter().position(|(r, _)| *r == id)?;
    Some(&ROTORS[i])
}

/// 叶轮物品 id 对应的能级。
pub fn rotor_tier(id: &str) -> Option<u8> {
    ROTOR_IDS.iter().find(|(r, _)| *r == id).map(|(_, t)| *t)
}

/// 装好指定叶轮的新汽轮机；叶轮 id 未知返回 `None`。
pub fn turbine_with(rotor_id: &str) -> Option<Turbine> {
    rotor_for(rotor_id).map(|r| Turbine::new(*r))
}

/// 进汽阀默认设定，毫升/秒：叶轮最佳流量 F。
pub fn valve_default_ml_s(r: &Rotor) -> u64 {
    r.best_ml_s * VALVE_DEFAULT_PERMILLE / 1000
}

/// 进汽阀最大设定，毫升/秒：1.5F。
pub fn valve_max_ml_s(r: &Rotor) -> u64 {
    r.best_ml_s * VALVE_MAX_PERMILLE / 1000
}

/// 把界面请求的进汽量限制在 0 至 1.5F 之间。
pub fn clamp_valve_ml_s(r: &Rotor, requested: u64) -> u64 {
    requested.min(valve_max_ml_s(r))
}

/// 冷凝水出口对一批进汽的整批排水量，毫升，向下取整；零头由汽轮机内部账本保留。
pub fn condensate_ml(steam_ml: Ml) -> Ml {
    steam_ml / 10 * WATER_PER_10_ML_STEAM + steam_ml % 10 * WATER_PER_10_ML_STEAM / 10
}

/// 进汽口按罐内剩余空间对上游供汽节流：返回实际接收的毫升数。
pub fn inlet_accept_ml(room_ml: Ml, offered_ml: Ml) -> Ml {
    offered_ml.min(room_ml)
}
