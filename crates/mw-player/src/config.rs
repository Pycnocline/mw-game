//! 全部手感参数。长度单位为方块，时间为秒。

use crate::cruise::CruiseConfig;
pub use crate::swim::LiquidFeel;
use crate::swim::DEFAULT_LAVA;
use crate::voxel::Surface;
use mw_physics::{MaterialDef, MaterialId, MaterialPairOverride, UniformGravity};

/// 默认起跳高度（格），与历史 `9.0² / (2 * 32.0)` 保持一致。
const DEFAULT_JUMP_HEIGHT: f32 = 81.0 / 64.0;

/// 一种地面相对普通地面的手感，三项都是倍率。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceFeel {
    /// 起步和转向的加速度。
    pub accel: f32,
    /// 松手后的减速度。越小越滑。
    pub friction: f32,
    /// 最高速度。
    pub speed: f32,
}

const fn feel(accel: f32, friction: f32, speed: f32) -> SurfaceFeel {
    SurfaceFeel {
        accel,
        friction,
        speed,
    }
}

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
    /// 滑翔时的（下落，水平）速度，格每秒；宿主每帧按手持物品写入，`None` 为不滑翔。
    pub glide: Option<(f32, f32)>,
    // 水平速度与加速度
    pub walk_speed: f32,
    pub sprint_speed: f32,
    pub crouch_speed: f32,
    pub ground_accel: f32,
    /// 蹬地加速时抓地力的倍率。只管起步和转向，松手滑行不受影响；滑的地面不吃。
    pub drive_grip: f32,
    pub ground_friction: f32,
    pub ice: SurfaceFeel,
    pub sand: SurfaceFeel,
    pub mud: SurfaceFeel,
    pub snow: SurfaceFeel,
    /// 玩家脚底与支撑面配对时的默认材质参数。
    pub player_material: MaterialDef,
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
    /// 流水推人速度的倍率。
    pub current_push: f32,
    pub water_vertical_accel: f32,
    pub swim_up_speed: f32,
    pub sink_speed: f32,
    pub water_exit_speed: f32,
    /// 熔岩介质的移动手感（约水的 0.4 倍，禁疾跑）。
    pub lava: LiquidFeel,
    /// 入水缓冲：入水瞬间下落速度超过阈值时按 `plunge_damp` 衰减并封顶。
    pub plunge_speed_threshold: f32,
    pub plunge_damp: f32,
    pub plunge_max_speed: f32,
    /// 浅水（液面高度低于半格）行走时的速度倍率。
    pub shallow_water_speed_scale: f32,
    // 攀爬：爬上与滑下梯子的速度
    pub climb_speed: f32,
    pub climb_accel: f32,
    // 飞行（创造模式）
    pub fly_speed: f32,
    pub fly_sprint_speed: f32,
    pub fly_vertical_speed: f32,
    pub fly_accel: f32,
    pub fly_friction: f32,
    pub fly_vertical_accel: f32,
    /// 超过疾飞速度的部分按每秒这个比例收掉。
    pub fly_brake: f32,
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
            glide: None,
            walk_speed: 4.3,
            sprint_speed: 5.6,
            crouch_speed: 1.4,
            ground_accel: 45.0,
            drive_grip: 2.4,
            ground_friction: 24.0,
            ice: feel(0.25, 0.12, 1.0),
            sand: feel(0.8, 1.6, 0.85),
            mud: feel(0.7, 2.0, 0.75),
            snow: feel(0.85, 1.2, 0.9),
            player_material: MaterialDef {
                static_friction: 0.98,
                kinetic_friction: 0.98,
                restitution: 0.0,
            },
            air_accel: 18.0,
            air_drag: 1.0,
            gravity: UniformGravity::overworld().magnitude() as f32,
            terminal_speed: 55.0,
            jump_speed: (2.0
                * UniformGravity::overworld().magnitude() as f32
                * DEFAULT_JUMP_HEIGHT)
                .sqrt(),
            coyote_time: 0.06,
            jump_buffer: 0.10,
            jump_repeat: 0.12,
            swim_speed: 2.4,
            swim_sprint_speed: 3.4,
            water_accel: 9.0,
            water_friction: 5.0,
            current_push: 1.0,
            water_vertical_accel: 18.0,
            swim_up_speed: 4.0,
            sink_speed: 1.6,
            water_exit_speed: 8.5,
            lava: DEFAULT_LAVA,
            plunge_speed_threshold: 8.0,
            plunge_damp: 0.22,
            plunge_max_speed: 9.0,
            shallow_water_speed_scale: 0.7,
            climb_speed: 2.4,
            climb_accel: 30.0,
            fly_speed: 10.9,
            fly_sprint_speed: 21.6,
            fly_vertical_speed: 7.5,
            fly_accel: 45.0,
            fly_friction: 55.0,
            fly_vertical_accel: 45.0,
            fly_brake: 14.0,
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

impl PlayerConfig {
    pub fn surface(&self, s: Surface) -> SurfaceFeel {
        match s {
            Surface::Plain => feel(1.0, 1.0, 1.0),
            Surface::Ice => self.ice,
            Surface::Sand => self.sand,
            Surface::Mud => self.mud,
            Surface::Snow => self.snow,
        }
    }

    /// 地面稳定材质标识对应的默认物理材质声明。
    pub fn surface_material(&self, id: &MaterialId) -> MaterialDef {
        match id.as_str() {
            "base:ice" => MaterialDef {
                static_friction: 0.12,
                kinetic_friction: 0.09,
                restitution: 0.0,
            },
            "base:sand" => MaterialDef {
                static_friction: 1.30,
                kinetic_friction: 1.20,
                restitution: 0.0,
            },
            "base:mud" => MaterialDef {
                static_friction: 1.60,
                kinetic_friction: 1.50,
                restitution: 0.0,
            },
            "base:snow" => MaterialDef {
                static_friction: 1.00,
                kinetic_friction: 0.90,
                restitution: 0.0,
            },
            _ => MaterialDef {
                static_friction: 0.98,
                kinetic_friction: 0.98,
                restitution: 0.0,
            },
        }
    }

    /// 玩家鞋底与标准地面材质的显式配对覆盖表。
    ///
    /// `base:plain` 走默认 `sqrt` 配对公式；其余标准地面使用显式覆盖，
    /// 未登记的扩展材质回退到默认 `sqrt` 配对。
    pub fn material_overrides(&self) -> Vec<MaterialPairOverride> {
        let player = MaterialId("base:player".to_owned());
        ["base:ice", "base:sand", "base:mud", "base:snow"]
            .into_iter()
            .map(|name| {
                let id = MaterialId(name.to_owned());
                let effective = self.surface_material(&id);
                MaterialPairOverride {
                    pair: (player.clone(), id),
                    effective,
                    source_pack: "base".to_owned(),
                }
            })
            .collect()
    }
}
