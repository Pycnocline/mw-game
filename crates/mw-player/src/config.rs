//! 全部手感参数。长度单位为方块，时间为秒。

use crate::cruise::CruiseConfig;

#[derive(Clone, Debug)]
pub struct PlayerConfig {
    // 时钟
    pub tick_hz: f32,
    pub max_steps_per_frame: u32,
    // 视角
    pub sensitivity: f32,
    pub pitch_limit: f32,
    // 身体
    pub radius: f32,
    pub height: f32,
    pub crouch_height: f32,
    pub eye_height: f32,
    pub crouch_eye_height: f32,
    pub eye_speed: f32,
    pub step_height: f32,
    /// 全部移动速度的倍率，命令 /speed 改它。
    pub speed_scale: f32,
    /// 装备给地面与游泳移动的倍率（疾行腰带），宿主每帧按穿戴写入。
    pub gear_scale: f32,
    // 水平速度与加速度
    pub walk_speed: f32,
    pub sprint_speed: f32,
    pub crouch_speed: f32,
    pub ground_accel: f32,
    pub ground_friction: f32,
    pub air_accel: f32,
    pub air_drag: f32,
    // 重力与跳跃
    pub gravity: f32,
    pub terminal_speed: f32,
    pub jump_speed: f32,
    pub coyote_time: f32,
    pub jump_buffer: f32,
    pub jump_repeat: f32,
    // 游泳
    pub swim_speed: f32,
    pub swim_sprint_speed: f32,
    pub water_accel: f32,
    pub water_friction: f32,
    pub water_vertical_accel: f32,
    pub swim_up_speed: f32,
    pub sink_speed: f32,
    pub water_exit_speed: f32,
    // 攀爬：爬上与滑下梯子的速度
    pub climb_speed: f32,
    // 飞行（创造模式）
    pub fly_speed: f32,
    pub fly_sprint_speed: f32,
    pub fly_vertical_speed: f32,
    pub fly_accel: f32,
    pub fly_friction: f32,
    pub fly_vertical_accel: f32,
    /// 自适应飞行与冲刺。
    pub cruise: CruiseConfig,
    /// 两次按键算作“连按”的最长间隔，秒。双击空格开关飞行、双击前进键疾跑共用。
    pub double_tap_window: f32,
    // 交互
    pub reach: f32,
    pub break_repeat_delay: f32,
    /// 创造模式按住左键连续破坏的间隔。
    pub creative_break_delay: f32,
    pub place_repeat_delay: f32,
    pub sprint_fov_boost: f32,
    pub fov_rate: f32,
}

impl Default for PlayerConfig {
    fn default() -> Self {
        Self {
            tick_hz: 120.0,
            max_steps_per_frame: 10,
            sensitivity: 0.0022,
            pitch_limit: 1.5533,
            radius: 0.3,
            height: 1.8,
            crouch_height: 1.5,
            eye_height: 1.62,
            crouch_eye_height: 1.27,
            eye_speed: 6.0,
            step_height: 0.6,
            speed_scale: 1.0,
            gear_scale: 1.0,
            walk_speed: 4.3,
            sprint_speed: 5.6,
            crouch_speed: 1.4,
            ground_accel: 90.0,
            ground_friction: 100.0,
            air_accel: 40.0,
            air_drag: 10.0,
            gravity: 32.0,
            terminal_speed: 55.0,
            jump_speed: 9.0,
            coyote_time: 0.06,
            jump_buffer: 0.10,
            jump_repeat: 0.12,
            swim_speed: 2.4,
            swim_sprint_speed: 3.4,
            water_accel: 14.0,
            water_friction: 8.0,
            water_vertical_accel: 18.0,
            swim_up_speed: 4.0,
            sink_speed: 1.6,
            water_exit_speed: 8.5,
            climb_speed: 2.4,
            fly_speed: 10.9,
            fly_sprint_speed: 21.6,
            fly_vertical_speed: 7.5,
            fly_accel: 120.0,
            fly_friction: 200.0,
            fly_vertical_accel: 120.0,
            cruise: CruiseConfig::default(),
            double_tap_window: 0.3,
            reach: 5.0,
            break_repeat_delay: 0.25,
            creative_break_delay: 0.15,
            place_repeat_delay: 0.2,
            sprint_fov_boost: 0.12,
            fov_rate: 8.0,
        }
    }
}
