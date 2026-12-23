//! 液体里的水平分速、俯仰三维游泳、潜行加速下沉与入水缓冲。

use crate::body::toward_f;
use crate::config::PlayerConfig;
use crate::input::MoveInput;
use crate::voxel::Medium;

/// 一种液体介质的移动手感参数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiquidFeel {
    pub speed: f32,
    pub sprint_speed: f32,
    pub accel: f32,
    pub friction: f32,
    pub vertical_accel: f32,
    pub up_speed: f32,
    pub sink_speed: f32,
    pub exit_speed: f32,
    pub allow_sprint: bool,
}

/// 熔岩介质的默认手感参数（约水的 0.4 倍，禁疾跑）。
pub const DEFAULT_LAVA: LiquidFeel = LiquidFeel {
    speed: 0.96,
    sprint_speed: 0.96,
    accel: 3.6,
    friction: 3.0,
    vertical_accel: 7.2,
    up_speed: 1.6,
    sink_speed: 0.65,
    exit_speed: 3.6,
    allow_sprint: false,
};

impl PlayerConfig {
    /// 按液体介质返回对应的移动手感参数。
    pub fn liquid_feel(&self, med: Medium) -> LiquidFeel {
        if med == Medium::Lava {
            return self.lava;
        }
        LiquidFeel {
            speed: self.swim_speed,
            sprint_speed: self.swim_sprint_speed,
            accel: self.water_accel,
            friction: self.water_friction,
            vertical_accel: self.water_vertical_accel,
            up_speed: self.swim_up_speed,
            sink_speed: self.sink_speed,
            exit_speed: self.water_exit_speed,
            allow_sprint: true,
        }
    }
}

/// 液体中的目标水平速率。允许疾跑且沿俯仰游泳时，按 `cos(pitch)` 分配水平与竖直分量。
pub(crate) fn horizontal_speed(
    c: &PlayerConfig,
    feel: LiquidFeel,
    sprinting: bool,
    pitch: f32,
    i: &MoveInput,
    amount: f32,
) -> f32 {
    let base = if sprinting && feel.allow_sprint {
        if i.forward > 0.1 && !i.jump && !i.sneak {
            feel.sprint_speed * pitch.cos().abs()
        } else {
            feel.sprint_speed
        }
    } else {
        feel.speed
    };
    base * amount * c.speed_scale * c.gear_scale
}

/// 推进液体中的竖直速度：入水超阈值先做缓冲衰减，再按跳跃/潜行/俯仰/自然下沉趋近目标。
#[allow(clippy::too_many_arguments)]
pub(crate) fn step_vertical(
    mut vel_y: f32,
    c: &PlayerConfig,
    feel: LiquidFeel,
    sprinting: bool,
    head_in_liquid: bool,
    entered_liquid: bool,
    pitch: f32,
    i: &MoveInput,
    dt: f32,
) -> f32 {
    if entered_liquid && vel_y < -c.plunge_speed_threshold {
        vel_y = (vel_y * c.plunge_damp).max(-c.plunge_max_speed);
    }
    let up = if i.jump {
        if head_in_liquid {
            feel.up_speed
        } else {
            0.0
        }
    } else if i.sneak {
        -feel.sink_speed * 2.0
    } else if sprinting && feel.allow_sprint && i.forward > 0.1 {
        let raw = (pitch.sin() * feel.sprint_speed * c.speed_scale * c.gear_scale)
            .clamp(-feel.up_speed, feel.up_speed);
        if head_in_liquid {
            raw
        } else {
            raw.min(0.0)
        }
    } else {
        -feel.sink_speed
    };
    toward_f(vel_y, up, feel.vertical_accel * dt)
}
