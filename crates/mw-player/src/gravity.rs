//! 重力对比开关：同一局里在现行手感和改统一重力之前的旧手感之间来回切，只用于实机比较。

use crate::config::PlayerConfig;
use mw_physics::MaterialDef;

/// 旧手感的重力，格/秒²。
const OLD_GRAVITY: f32 = 32.0;
/// 旧手感的起跳速度，跳高仍是 `81/64` 格。
const OLD_JUMP_SPEED: f32 = 9.0;
/// 和旧重力配套的起步抓地倍率与鞋底摩擦系数（静、动）。
const OLD_DRIVE_GRIP: f32 = 1.6;
const OLD_SOLE: MaterialDef = MaterialDef {
    static_friction: 0.90,
    kinetic_friction: 0.75,
    restitution: 0.0,
};

impl PlayerConfig {
    /// 现在是不是旧手感。
    pub fn old_gravity(&self) -> bool {
        self.gravity == OLD_GRAVITY
    }

    /// 换重力手感。重力、起跳速度和为它校过的摩擦参数一起换，其余设置（含移动倍率）不动。
    pub fn set_old_gravity(&mut self, old: bool) {
        let now = Self::default();
        (
            self.gravity,
            self.jump_speed,
            self.drive_grip,
            self.player_material,
        ) = if old {
            (OLD_GRAVITY, OLD_JUMP_SPEED, OLD_DRIVE_GRIP, OLD_SOLE)
        } else {
            (
                now.gravity,
                now.jump_speed,
                now.drive_grip,
                now.player_material,
            )
        };
    }
}
