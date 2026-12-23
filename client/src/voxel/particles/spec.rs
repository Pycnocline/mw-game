//! 粒子发射器数据描述与确定性随机数。

use super::{Particle, ParticleLevel, ParticleSource};

/// 内置粒子精灵编号（对应渲染端小粒子图集的层号）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum ParticleSprite {
    /// 烟团。
    Smoke = 0,
    /// 火花。
    Spark = 1,
    /// 气泡。
    Bubble = 2,
    /// 水花。
    Splash = 3,
    /// 尘屑。
    Dust = 4,
}

impl ParticleSprite {
    /// 内置粒子图集总层数。
    pub const COUNT: usize = 5;

    /// 转换为纹理数组层号。
    pub fn layer(self) -> u16 {
        self as u16
    }
}

/// 确定性 SplitMix64 伪随机数发生器，可按种子复现。
#[derive(Clone, Debug)]
pub struct ParticleRng {
    state: u64,
}

impl ParticleRng {
    /// 用给定种子初始化。
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// 生成下一个 `u64`。
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// 生成 `[0.0, 1.0)` 均匀浮点数。
    pub fn unit(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u64 << 24) as f32)
    }

    /// 生成 `[lo, hi]` 区间内的浮点数。
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
}

/// 发射形状。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EmitterShape {
    /// 单点发射。
    Point,
    /// 轴对齐盒内均匀采样（半边长）。
    Box([f32; 3]),
    /// 球体内采样（半径）。
    Sphere(f32),
}

/// 数据驱动的发射器描述。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EmitterSpec {
    /// 世界坐标中心（格）。
    pub origin: [f32; 3],
    /// 发射形状。
    pub shape: EmitterShape,
    /// 基础发射数量。
    pub count: u32,
    /// 初速度下界（格每秒）。
    pub vel_min: [f32; 3],
    /// 初速度上界（格每秒）。
    pub vel_max: [f32; 3],
    /// 寿命下界（秒）。
    pub life_min: f32,
    /// 寿命上界（秒）。
    pub life_max: f32,
    /// 出生半边长下界（格）。
    pub size_min: f32,
    /// 出生半边长上界（格）。
    pub size_max: f32,
    /// 到期尺寸倍率。
    pub end_size_scale: f32,
    /// 颜色与不透明度。
    pub color: [f32; 4],
    /// 贴图来源。
    pub source: ParticleSource,
    /// 重力系数（负值为上浮）。
    pub gravity: f32,
    /// 线性阻力系数（每秒）。
    pub drag: f32,
    /// 是否与方块碰撞并落地停住。
    pub collide: bool,
    /// 是否在贴图上截取小块 UV（碎屑用）。
    pub uv_chip: bool,
}

impl EmitterSpec {
    /// 按粒子档位缩放发射数量。
    pub(super) fn scaled_count(&self, level: ParticleLevel) -> u32 {
        if self.count == 0 || level == ParticleLevel::Off {
            return 0;
        }
        if level == ParticleLevel::All {
            return self.count;
        }
        ((self.count as f32 * level.density()).ceil() as u32).max(1)
    }

    pub(super) fn spawn(&self, rng: &mut ParticleRng) -> Particle {
        let offset = match self.shape {
            EmitterShape::Point => [0.0; 3],
            EmitterShape::Box(half) => std::array::from_fn(|i| rng.range(-half[i], half[i])),
            EmitterShape::Sphere(r) => {
                let z = rng.range(-1.0, 1.0);
                let theta = rng.range(0.0, std::f32::consts::TAU);
                let rad = r * rng.unit().cbrt();
                let s = (1.0 - z * z).max(0.0).sqrt();
                [rad * s * theta.cos(), rad * z, rad * s * theta.sin()]
            }
        };
        let pos = std::array::from_fn(|i| self.origin[i] + offset[i]);
        let vel = std::array::from_fn(|i| rng.range(self.vel_min[i], self.vel_max[i]));
        let max_life = rng.range(self.life_min.max(0.01), self.life_max.max(self.life_min));
        let size = rng.range(self.size_min.max(0.005), self.size_max.max(self.size_min));
        let uv = if self.uv_chip {
            let w = 0.25;
            let u0 = rng.range(0.0, 1.0 - w);
            let v0 = rng.range(0.0, 1.0 - w);
            [u0, v0, u0 + w, v0 + w]
        } else {
            [0.0, 0.0, 1.0, 1.0]
        };
        Particle {
            pos,
            prev_pos: pos,
            vel,
            age: 0.0,
            max_life,
            size,
            end_size: size * self.end_size_scale,
            color: self.color,
            source: self.source,
            gravity: self.gravity,
            drag: self.drag,
            collide: self.collide,
            block_light: 0,
            sky_light: 15,
            spin: rng.range(0.0, std::f32::consts::TAU),
            uv,
        }
    }
}

pub(super) fn advance_particle(
    p: &mut Particle,
    dt: f32,
    solid: &impl Fn([i32; 3]) -> bool,
    light: &impl Fn([i32; 3]) -> (u8, u8),
) -> bool {
    p.age += dt;
    if p.age >= p.max_life {
        p.max_life = 0.0;
        return false;
    }
    p.prev_pos = p.pos;
    let (next_pos, next_vel) = integrate(p.pos, p.vel, p.gravity, p.drag, dt);
    if p.collide {
        let cell = next_pos.map(|v| v.floor() as i32);
        if solid(cell) {
            let landed_y = if p.vel[1] <= 0.0 && next_pos[1] < p.pos[1] {
                (cell[1] + 1) as f32 + 0.02
            } else {
                p.pos[1]
            };
            p.pos = [p.pos[0], landed_y, p.pos[2]];
            p.vel = [0.0; 3];
        } else {
            p.pos = next_pos;
            p.vel = next_vel;
        }
    } else {
        p.pos = next_pos;
        p.vel = next_vel;
    }
    let (block_light, sky_light) = light(p.pos.map(|v| v.floor() as i32));
    p.block_light = block_light.min(15);
    p.sky_light = sky_light.min(15);
    true
}

fn integrate(
    pos: [f32; 3],
    vel: [f32; 3],
    gravity: f32,
    drag: f32,
    dt: f32,
) -> ([f32; 3], [f32; 3]) {
    let g = [0.0, -super::BASE_GRAVITY * gravity, 0.0];
    let d = drag.max(0.0);
    if d > 1e-4 {
        let e = (-d * dt).exp();
        let k = (1.0 - e) / d;
        let next_pos = std::array::from_fn(|i| {
            let v_inf = g[i] / d;
            pos[i] + v_inf * dt + (vel[i] - v_inf) * k
        });
        let next_vel = std::array::from_fn(|i| {
            let v_inf = g[i] / d;
            v_inf + (vel[i] - v_inf) * e
        });
        (next_pos, next_vel)
    } else {
        let half_dt2 = 0.5 * dt * dt;
        let next_pos = std::array::from_fn(|i| pos[i] + vel[i] * dt + g[i] * half_dt2);
        let next_vel = std::array::from_fn(|i| vel[i] + g[i] * dt);
        (next_pos, next_vel)
    }
}
