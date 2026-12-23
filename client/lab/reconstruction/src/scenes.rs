//! 训练和验证的独立小场景。按帧号求机位与生物姿态，不读取验收景观、存档或墙钟。
use glam::Vec3;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::{
    actor_mesh::{actor_meshes, ActorDraw},
    actors::ActorRenderInstance,
    sky::{SkyState, Weather},
};
use mw_world::environment::{Environment, WeatherRegistry, DEFAULT_DAY_MS, WEATHER_RAIN};
use std::cell::OnceCell;
use terrain::{Terrain, GROUND};

mod extra;
mod palette;
mod terrain;
#[cfg(test)]
mod tests;

pub use palette::tiles;

/// 种子最高位区分数据集，接下来两位标识场景，其余 61 位由调用者提供。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Split {
    /// 用于拟合。
    Train,
    /// 留出评估。
    Validation,
}

impl Split {
    /// 目录和清单中共用的标识。
    pub fn name(self) -> &'static str {
        match self {
            Self::Train => "train",
            Self::Validation => "validation",
        }
    }
}

/// 每种场景在两组中有不同机位、布局和时刻。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    /// 白天的草木与移动生物。
    Meadow = 0,
    /// 雨雾中的水面。
    Rain = 1,
    /// 带窗、灯和机器阵列的室内。
    Workshop = 2,
    /// 夜间沿灯路快速转头。
    Turn = 3,
}

impl Scene {
    /// 一个基础种子要导出的全部场景。
    pub const ALL: [Self; 4] = [Self::Meadow, Self::Rain, Self::Workshop, Self::Turn];

    /// 目录和清单中共用的标识。
    pub fn name(self) -> &'static str {
        match self {
            Self::Meadow => "meadow",
            Self::Rain => "rain",
            Self::Workshop => "workshop",
            Self::Turn => "turn",
        }
    }
}

/// 小场景离线采样机位，调用者显式选择。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// 原有的往复路径，所有种子都走动。
    Original,
    /// 按种子低两位分别取静止、慢速、常速和中速路径。
    Motion,
    /// 沿一排立柱横移，速度规则同 Motion。
    Stress,
}

/// 共享几何与天气的连续帧。两次上传使用同一批区块，渲染器各自保留自己的历史。
pub struct Sequence {
    seed: u64,
    scene: Scene,
    route: Route,
    pub(super) extra: bool,
    terrain: OnceCell<Result<Terrain, String>>,
}

impl Sequence {
    /// 从基础种子的低 61 位生成一条序列。
    pub fn new(split: Split, scene: Scene, seed: u64) -> Self {
        Self::for_route(split, scene, seed, Route::Original)
    }

    /// 选择机位后才开始缓存地形，立柱只用于横移实验。
    pub(super) fn for_route(split: Split, scene: Scene, seed: u64, route: Route) -> Self {
        let tag = (u64::from(split == Split::Validation) << 63) | ((scene as u64) << 61);
        Self {
            scene,
            route,
            extra: false,
            seed: tag | (seed & ((1 << 61) - 1)),
            terrain: OnceCell::new(),
        }
    }

    /// 包含数据集与场景位的完整种子，供导出清单记录。
    pub fn seed(&self) -> u64 {
        self.seed
    }

    fn variant(&self) -> i32 {
        (self.seed >> 63) as i32
    }

    fn hour(&self) -> f32 {
        let start = if self.extra {
            match self.scene {
                Scene::Meadow => 16.,
                Scene::Rain => 18.,
                Scene::Workshop => 11.,
                Scene::Turn => 3.,
            }
        } else {
            match self.scene {
                Scene::Meadow => 10.,
                Scene::Rain => 7.,
                Scene::Workshop => 17.,
                Scene::Turn => 21.,
            }
        };
        start + self.variant() as f32 + (self.seed % 60) as f32 / 60.
    }

    /// 向已用 [`tiles`] 初始化的渲染器上传一次地形，并设置时刻、雾和降雨。
    pub fn upload(&self, gpu: &mut Renderer) -> Result<(), String> {
        let terrain = self
            .terrain
            .get_or_init(|| self.terrain())
            .as_ref()
            .map_err(Clone::clone)?;
        let weather = WeatherRegistry::new();
        let mut env = Environment::new(DEFAULT_DAY_MS)?;
        gpu.time_of_day = self.hour() / 24.;
        env.set_time_of_day((gpu.time_of_day * DEFAULT_DAY_MS as f32) as u64);
        let (v, device) = gpu.voxels().ok_or("尚未启用体素渲染")?;
        v.fog = if self.scene == Scene::Rain {
            env.set_weather(WEATHER_RAIN, &weather)?;
            if self.extra {
                [9., 25.]
            } else {
                [6., 19.]
            }
        } else {
            [16., 28.]
        };
        let view = env.view(&weather);
        v.sky_override = Some(SkyState::from_environment(&view));
        v.set_rain(Weather::of(&view).rain, &terrain.rain, 0.);
        v.clear();
        v.upload(device, &terrain.meshes);
        Ok(())
    }

    fn speed(&self) -> f32 {
        if self.route == Route::Original {
            return 1.;
        }
        [0., 0.2, 1., 0.65][(self.seed % 4) as usize]
    }

    /// 记录机位是否移动，生物与风始终按真实帧号推进。
    pub(super) fn path(&self) -> &'static str {
        if self.speed() == 0. {
            "still"
        } else {
            "walk"
        }
    }

    /// 每秒 60 帧。任意帧均可单独重算。
    pub fn frame(&self, index: u32) -> Frame<'static> {
        let time = index as f32 / 60.;
        let t = time * self.speed();
        let side = 1. - 2. * self.variant() as f32;
        let (x, z) = if self.route == Route::Stress {
            (-1.6 + 6.2 * t, 8.)
        } else {
            (0.65 + (1.2 * t).sin(), 8. - 2.4 * t.sin())
        };
        let height = if self.extra { 2.35 } else { 1.65 };
        let eye = Vec3::new(side * x, GROUND as f32 + height + 0.04 * (12. * t).sin(), z);
        let yaw = side
            * if self.scene == Scene::Turn {
                (6. * t).sin()
            } else if self.route == Route::Stress {
                0.
            } else {
                0.18 * t.sin() - 0.08
            };
        let yaw = if self.extra { -yaw + side * 0.12 } else { yaw };
        let pitch = if self.extra {
            -0.24
        } else if self.scene == Scene::Rain {
            -0.3
        } else {
            -0.13
        };
        Frame {
            eye: eye.into(),
            forward: Vec3::new(yaw.sin(), pitch, -yaw.cos()).normalize(),
            up: Vec3::Y,
            seconds: time + (self.seed % 997) as f32 / 60.,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: 70.,
            far: 64.,
        }
    }

    fn actor(&self, index: u32) -> ActorDraw {
        let phase = index as f32 / 60. + self.variant() as f32;
        let (s, c) = (if self.extra { phase * 1.6 + 2. } else { phase }).sin_cos();
        ActorDraw {
            actor: ActorRenderInstance {
                id: 1,
                kind_name: "base:wanderer".into(),
                pos: [2.2 * s, GROUND as f32, 1.5 - c],
                yaw: (2.2 * c).atan2(s).rem_euclid(std::f32::consts::TAU),
                half_width: 0.4,
                height: 1.1,
            },
            tile: palette::BODY,
            eye_tile: palette::EYES,
            skin: None,
            creature: None,
            anim: Default::default(),
            tip: Default::default(),
            block_light: 0,
            sky_light: 255,
            hurt: 0.0,
        }
    }

    /// 录制该帧前更新移动生物；风、水和雨由同一帧的 `seconds` 驱动。
    pub fn animate(&self, gpu: &mut Renderer, index: u32) -> Result<(), String> {
        if self.scene == Scene::Meadow {
            let (v, device) = gpu.voxels().ok_or("尚未启用体素渲染")?;
            let meshes = actor_meshes(&[self.actor(index)], u64::from(index) + 1);
            v.set_dynamic(device, &meshes);
        }
        Ok(())
    }
}
