//! 自适应飞行与朝准星冲刺：只决定“该飞多快”，不移动身体、不改镜头。
//!
//! 边界：本模块读 [`VoxelView`]，每帧产出一个 [`Drive`]，由飞行物理步（`flight`）执行。
//! 移动、碰撞和重力仍归 [`crate::Body`]，改重力方向的工作不需要改这里的规则。
//!
//! 规则：没指定速度时（自动），离方块近保持普通飞行速度、四周越空越快；指定了速度就按它飞，
//! 疾跑再加倍。两种情况前方有东西时都按距离减速。
//! 没加载的区块按实心处理（见 [`crate::voxel`]），所以飞向加载边界也会自动减速。

mod probe;

use crate::voxel::VoxelView;
use glam::{DVec3, Vec3};
use probe::{clearance, surroundings};

/// 全部参数。长度单位为方块，时间为秒。
#[derive(Clone, Debug)]
pub struct CruiseConfig {
    /// 四周全空时的自动速度。
    pub open_speed: f32,
    /// 朝准星冲刺的速度。
    pub dash_speed: f32,
    /// 任何情况下的硬上限。联机服务端按略高于它的值核对。
    pub max_speed: f32,
    /// 最近的方块在这个距离内时不加速。
    pub near: f32,
    /// 最近的方块超过这个距离时达到 `open_speed`。也是探测距离。
    pub far: f32,
    /// 前方限速 = 到表面的距离 / `brake_time`。
    pub brake_time: f32,
    /// 画面只准备到前方某处时：限速 = (距离 - `horizon_gap`) / `horizon_time`。
    pub horizon_gap: f32,
    pub horizon_time: f32,
    /// 冲刺停下时离表面的距离。
    pub stop_gap: f32,
    /// 每秒加速的指数率。减速立即生效。
    pub ramp: f32,
    /// 玩家能指定的最慢速度，方便贴着方块搭建。
    pub min_speed: f32,
}

impl Default for CruiseConfig {
    fn default() -> Self {
        Self {
            open_speed: 100.0,
            dash_speed: 160.0,
            max_speed: 200.0,
            near: 4.0,
            far: 48.0,
            brake_time: 0.35,
            horizon_gap: 24.0,
            horizon_time: 0.6,
            stop_gap: 2.0,
            ramp: 2.0,
            min_speed: 2.0,
        }
    }
}

/// 这一帧为什么飞得比想要的慢。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CruiseLimit {
    /// 前方地形还没准备好。
    Loading,
    /// 前方有方块。
    Obstacle,
}

/// 飞行物理步要执行的结果。默认值等于原来的手动飞行。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drive {
    /// 手动飞行，水平与竖直速度都乘这个倍率。
    Scale(f32),
    /// 冲刺：直接按这个速度飞。
    Dash(Vec3),
}

impl Default for Drive {
    fn default() -> Self {
        Drive::Scale(1.0)
    }
}

/// 身体的位置和大小，探测用。
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub feet: DVec3,
    pub radius: f32,
    pub height: f32,
}

/// 本帧的飞行意图。
#[derive(Clone, Copy, Debug)]
pub struct Intent {
    /// 方向键合成的移动方向，可以为零。
    pub wish: Vec3,
    /// 准星方向。
    pub look: Vec3,
    /// 不加速时的速度（普通或疾跑飞行速度）。
    pub base: f32,
    /// 疾跑键按着：指定的速度加倍。
    pub sprint: bool,
}

#[derive(Clone, Debug)]
pub struct Cruise {
    /// 宿主决定是否启用。关着时飞行和以前完全一样。
    pub enabled: bool,
    dash: bool,
    /// 玩家指定的速度，方块每秒；`None` 是自动。
    chosen: Option<f32>,
    limit: Option<CruiseLimit>,
    /// 当前自动速度。
    auto: f32,
    dash_now: f32,
    speed: f32,
    horizon: Option<f32>,
    /// 由 `horizon` 平滑出来的限速。
    cap: f32,
}

impl Default for Cruise {
    fn default() -> Self {
        Self {
            enabled: false,
            dash: false,
            chosen: None,
            limit: None,
            auto: 0.0,
            dash_now: 0.0,
            speed: 0.0,
            horizon: None,
            cap: f32::INFINITY,
        }
    }
}

impl Cruise {
    /// 冲刺键是否按着。
    pub fn set_dash(&mut self, held: bool) {
        self.dash = held;
    }

    pub fn dashing(&self) -> bool {
        self.enabled && self.dash
    }

    /// 宿主报告前方画面准备到多远（没加载、没出网格的地方不该飞进去）。`None` 不限。
    pub fn set_horizon(&mut self, ahead: Option<f32>) {
        self.horizon = ahead;
    }

    /// 画面限速平滑地升降；永远不低于普通飞行速度。
    fn horizon_cap(&mut self, c: &CruiseConfig, base: f32, dt: f32) -> f32 {
        let goal = self.horizon.map_or(c.max_speed, |h| {
            ((h - c.horizon_gap) / c.horizon_time).clamp(base, c.max_speed.max(base))
        });
        let from = self.cap.min(c.max_speed).max(base);
        let k = 1.0 - (-4.0 * dt).exp();
        self.cap = from + (goal - from) * k;
        self.cap
    }

    /// 指定飞行速度（方块每秒），`None` 回到自动。超出范围的值在飞行时收回范围内。
    pub fn set_speed(&mut self, speed: Option<f32>) {
        self.chosen = speed;
    }

    pub fn chosen(&self) -> Option<f32> {
        self.chosen
    }

    /// 上一帧被什么限了速。
    pub fn limit(&self) -> Option<CruiseLimit> {
        self.limit
    }

    /// 上一次算出的目标速度，方块每秒。界面显示用。
    pub fn speed(&self) -> f32 {
        self.speed
    }

    /// 停飞、传送或失焦时清掉加速过程。指定的速度保留。
    pub fn reset(&mut self) {
        self.dash = false;
        self.auto = 0.0;
        self.dash_now = 0.0;
        self.speed = 0.0;
        self.horizon = None;
        self.cap = f32::INFINITY;
        self.limit = None;
    }

    /// 每帧一次，仅在飞行中调用。
    pub fn plan<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        c: &CruiseConfig,
        body: Shape,
        intent: Intent,
        dt: f32,
    ) -> Drive {
        self.limit = None;
        if !self.enabled || intent.base <= 0.0 {
            self.speed = intent.base;
            return Drive::default();
        }
        let grow = (c.ramp * dt).exp();
        let cap = self.horizon_cap(c, intent.base, dt);
        if self.dash {
            let dir = intent.look.normalize_or_zero();
            let room = (clearance(v, body, dir, c.far * 2.0) - c.stop_gap).max(0.0);
            let limit = c.dash_speed.min(cap).min(room / c.brake_time);
            self.dash_now = (self.dash_now.max(intent.base) * grow * grow).min(limit);
            self.auto = 0.0;
            self.speed = self.dash_now;
            return Drive::Dash(dir * self.dash_now);
        }
        self.dash_now = 0.0;
        let wish = intent.wish.normalize_or_zero();
        if let Some(chosen) = self.chosen {
            self.auto = 0.0;
            let want = chosen.clamp(c.min_speed, c.max_speed);
            let want = (want * if intent.sprint { 2.0 } else { 1.0 }).min(c.max_speed);
            let mut speed = want;
            if wish != Vec3::ZERO {
                let room = (clearance(v, body, wish, c.far) - c.stop_gap).max(0.0);
                // 贴着方块时也不比普通飞行慢（选的速度更慢时按选的）。
                let brake = (room / c.brake_time).max(intent.base);
                if room < c.far - c.stop_gap && brake < speed {
                    speed = brake;
                    self.limit = Some(CruiseLimit::Obstacle);
                }
            }
            if cap < speed {
                speed = cap;
                self.limit = Some(CruiseLimit::Loading);
            }
            self.speed = speed;
            return Drive::Scale(speed / intent.base);
        }
        let target = if wish == Vec3::ZERO {
            // 停着时从头加速：点一下方向键只挪一小步。
            intent.base
        } else {
            let near = surroundings(v, body, c.far);
            let t = ((near - c.near) / (c.far - c.near)).clamp(0.0, 1.0);
            let open =
                intent.base + (c.open_speed - intent.base).max(0.0) * t * t * (3.0 - 2.0 * t);
            let room = (clearance(v, body, wish, c.far) - c.stop_gap).max(0.0);
            open.min((room / c.brake_time).max(intent.base))
        };
        self.auto = target.min(self.auto.max(intent.base) * grow);
        if cap < self.auto {
            self.limit = Some(CruiseLimit::Loading);
        }
        self.speed = self.auto.min(cap);
        Drive::Scale(self.speed / intent.base)
    }
}
