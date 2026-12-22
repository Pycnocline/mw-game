//! 自适应飞行与朝准星冲刺：只决定“该飞多快”，不移动身体、不改镜头。
//!
//! 边界：本模块读 [`VoxelView`]，每帧产出一个 [`Drive`]，由飞行物理步（`flight`）执行。
//! 移动、碰撞和重力仍归 [`crate::Body`]，改重力方向的工作不需要改这里的规则。
//!
//! 规则：离方块近时保持普通飞行速度；四周越空越快；前方有东西时按距离减速。
//! 没加载的区块按实心处理（见 [`crate::voxel`]），所以飞向加载边界也会自动减速。

use crate::voxel::{Medium, VoxelView};
use glam::{IVec3, Vec3};

/// 全部参数。长度单位为方块，时间为秒。
#[derive(Clone, Debug)]
pub struct CruiseConfig {
    /// 四周全空时的自动速度。
    pub open_speed: f32,
    /// 朝准星冲刺的速度。
    pub dash_speed: f32,
    /// 任何档位下的硬上限。联机服务端按略高于它的值核对。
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
    /// 滚轮档位的速度倍率，从慢到快。
    pub gears: [f32; 4],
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
            gears: [0.25, 0.5, 1.0, 2.0],
        }
    }
}

const DEFAULT_GEAR: usize = 2;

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
    pub feet: Vec3,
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
}

#[derive(Clone, Debug)]
pub struct Cruise {
    /// 宿主决定是否启用。关着时飞行和以前完全一样。
    pub enabled: bool,
    dash: bool,
    gear: usize,
    /// 当前自动速度（未乘档位）。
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
            gear: DEFAULT_GEAR,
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

    /// 滚轮换档：正数更快。返回新档位的倍率。
    pub fn shift_gear(&mut self, c: &CruiseConfig, steps: i32) -> f32 {
        let top = c.gears.len() as i32 - 1;
        self.gear = (self.gear as i32).saturating_add(steps).clamp(0, top) as usize;
        c.gears[self.gear]
    }

    pub fn gear(&self, c: &CruiseConfig) -> f32 {
        c.gears[self.gear]
    }

    /// 上一次算出的目标速度，方块每秒。界面显示用。
    pub fn speed(&self) -> f32 {
        self.speed
    }

    /// 停飞、传送或失焦时清掉加速过程。档位保留。
    pub fn reset(&mut self) {
        self.dash = false;
        self.auto = 0.0;
        self.dash_now = 0.0;
        self.speed = 0.0;
        self.horizon = None;
        self.cap = f32::INFINITY;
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
        if !self.enabled || intent.base <= 0.0 {
            self.speed = intent.base;
            return Drive::default();
        }
        let gear = c.gears[self.gear];
        let grow = (c.ramp * dt).exp();
        let cap = self.horizon_cap(c, intent.base, dt);
        if self.dash {
            let dir = intent.look.normalize_or_zero();
            let room = (clearance(v, body, dir, c.far * 2.0) - c.stop_gap).max(0.0);
            let limit = (c.dash_speed * gear).min(cap).min(room / c.brake_time);
            self.dash_now = (self.dash_now.max(intent.base) * grow * grow).min(limit);
            self.auto = 0.0;
            self.speed = self.dash_now;
            return Drive::Dash(dir * self.dash_now);
        }
        self.dash_now = 0.0;
        let wish = intent.wish.normalize_or_zero();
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
        self.speed = (self.auto * gear).min(cap);
        Drive::Scale(self.speed / intent.base)
    }
}

fn solid<V: VoxelView + ?Sized>(v: &V, c: IVec3) -> bool {
    v.medium(c) == Medium::Solid
}

/// 从 `origin` 沿单位向量 `dir` 到第一个实心格的距离，最多 `max`。
fn ray<V: VoxelView + ?Sized>(v: &V, origin: Vec3, dir: Vec3, max: f32) -> f32 {
    let mut cell = origin.floor().as_ivec3();
    if solid(v, cell) {
        return 0.0;
    }
    let mut next = Vec3::splat(f32::INFINITY);
    let mut delta = Vec3::splat(f32::INFINITY);
    let mut step = IVec3::ZERO;
    for a in 0..3 {
        if dir[a] != 0.0 {
            step[a] = dir[a].signum() as i32;
            let face = cell[a] + i32::from(step[a] > 0);
            next[a] = (face as f32 - origin[a]) / dir[a];
            delta[a] = 1.0 / dir[a].abs();
        }
    }
    loop {
        let a = if next.x <= next.y && next.x <= next.z {
            0
        } else if next.y <= next.z {
            1
        } else {
            2
        };
        let t = next[a];
        if t >= max {
            return max;
        }
        cell[a] += step[a];
        next[a] += delta[a];
        if solid(v, cell) {
            return t;
        }
    }
}

/// 整个身体沿 `dir` 能走多远：取身体八个角和中心各一条射线里最短的。
fn clearance<V: VoxelView + ?Sized>(v: &V, b: Shape, dir: Vec3, max: f32) -> f32 {
    if dir == Vec3::ZERO {
        return max;
    }
    let r = b.radius * 0.95;
    let center = b.feet + Vec3::Y * (b.height * 0.5);
    let mut best = ray(v, center, dir, max);
    for x in [-r, r] {
        for y in [0.05, b.height - 0.05] {
            for z in [-r, r] {
                best = best.min(ray(v, b.feet + Vec3::new(x, y, z), dir, max));
            }
        }
    }
    best
}

/// 四周最近的方块有多远：向六个面和八个斜角各探一次。
fn surroundings<V: VoxelView + ?Sized>(v: &V, b: Shape, max: f32) -> f32 {
    let center = b.feet + Vec3::Y * (b.height * 0.5);
    let axes = [Vec3::X, Vec3::Y, Vec3::Z, -Vec3::X, -Vec3::Y, -Vec3::Z];
    let diagonals = (0..8).map(|i| {
        let s = |bit: i32| if i & bit == 0 { 1.0 } else { -1.0 };
        Vec3::new(s(1), s(2), s(4)).normalize()
    });
    axes.into_iter()
        .chain(diagonals)
        .fold(max, |near, d| near.min(ray(v, center, d, near)))
}
