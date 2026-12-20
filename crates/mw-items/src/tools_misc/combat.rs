//! 战斗相关：生物探测器、盾牌格挡、安抚护符。

use super::{dist2, Pos};

/// 生物探测器的探测半径，单位格。
pub const SENSOR_RADIUS: u32 = 24;
/// 守护生物转敌对的默认半径。
pub const GUARD_RADIUS: u32 = 16;
/// 佩戴安抚护符后的转敌对半径。
pub const CALM_RADIUS: u32 = 8;

/// 生物阵营。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Faction {
    /// 敌对生物。
    Hostile,
    /// 中立生物。
    Neutral,
    /// 玩家。
    Player,
}

/// 生物探测器输出信号：半径内有敌对生物即输出，只认敌对，不认玩家与中立。
/// 无状态：敌人离开后下一次判定信号自然撤销。
pub fn sensor_signal(origin: Pos, mobs: &[(Pos, Faction)]) -> bool {
    let r = u64::from(SENSOR_RADIUS);
    mobs.iter()
        .any(|&(p, f)| f == Faction::Hostile && dist2(origin, p) <= r * r)
}

/// 盾牌材质。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShieldKind {
    /// 木盾。
    Wood,
    /// 青铜盾。
    Bronze,
    /// 钢盾。
    Steel,
    /// 钛盾。
    Titanium,
}

impl ShieldKind {
    /// 满值：100 / 150 / 200 / 250（青铜、钢、钛为建议值）。
    pub fn full_value(self) -> u32 {
        match self {
            ShieldKind::Wood => 100,
            ShieldKind::Bronze => 150,
            ShieldKind::Steel => 200,
            ShieldKind::Titanium => 250,
        }
    }
}

/// 水平面上的方向向量（x、z）。
pub type Dir = (i32, i32);

/// 攻击来向是否落在正前方左右各 45 度内（含边界）。零向量不算。
pub fn within_guard_arc(facing: Dir, from: Dir) -> bool {
    let (fx, fz) = (i64::from(facing.0), i64::from(facing.1));
    let (ax, az) = (i64::from(from.0), i64::from(from.1));
    let dot = fx * ax + fz * az;
    let cross = fx * az - fz * ax;
    dot > 0 && cross.abs() <= dot
}

/// 一面盾的当前格挡值。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shield {
    /// 材质。
    pub kind: ShieldKind,
    /// 当前剩余的格挡值。
    pub value: u32,
}

impl Shield {
    /// 满值的新盾。
    pub fn new(kind: ShieldKind) -> Self {
        Self {
            kind,
            value: kind.full_value(),
        }
    }

    /// 受到一次攻击，返回穿透到玩家身上的伤害。只有按住右键举盾（`raised`）
    /// 且攻击来自正前方 45 度内才格挡，格挡值先抵扣伤害。
    pub fn guard(&mut self, raised: bool, facing: Dir, from: Dir, damage: u32) -> u32 {
        if !raised || !within_guard_arc(facing, from) {
            return damage;
        }
        let absorbed = damage.min(self.value);
        self.value -= absorbed;
        damage - absorbed
    }
}

/// 守护生物转敌对的半径：佩戴安抚护符为 8，否则 16。
pub fn guard_radius(calm_charm: bool) -> u32 {
    if calm_charm {
        CALM_RADIUS
    } else {
        GUARD_RADIUS
    }
}

/// 守护生物此刻是否敌对：已转敌对的不受护符影响；否则玩家在半径内（含边界）才转。
pub fn guardian_hostile(already_hostile: bool, calm_charm: bool, dist2_to_player: u64) -> bool {
    let r = u64::from(guard_radius(calm_charm));
    already_hostile || dist2_to_player <= r * r
}
