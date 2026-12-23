//! 通用纯 CPU 粒子模拟：固定容量环形缓冲、确定性随机、解析阻尼积分与可选方块碰撞。
//!
//! 只负责表现数据，不依赖窗口、显卡或游戏规则，不写回世界状态与存档。

mod presets;
mod spec;
#[cfg(test)]
mod tests;

pub use presets::{
    block_break, block_dig, block_place, death_smoke, eating_crumb, explosion_debris,
    explosion_smoke, hit_spark, underwater_bubble, water_splash,
};
pub use spec::{EmitterShape, EmitterSpec, ParticleRng, ParticleSprite};

/// 默认粒子环形缓冲容量。
pub const DEFAULT_CAPACITY: usize = 8192;
/// 粒子基础重力加速度（格每平方秒）。
pub const BASE_GRAVITY: f32 = 9.8;
/// 单步最大推进时长，防止窗口切后台恢复后一帧飞太远。
pub const MAX_STEP_DT: f32 = 0.1;

/// 粒子显示档位（与设置项对应）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ParticleLevel {
    /// 全部粒子。
    #[default]
    All,
    /// 减少数量，保留反馈。
    Reduced,
    /// 关闭：不发射、不推进、不绘制。
    Off,
}

impl ParticleLevel {
    /// 当前档位的数量倍率。
    pub fn density(self) -> f32 {
        match self {
            Self::All => 1.0,
            Self::Reduced => 0.35,
            Self::Off => 0.0,
        }
    }
}

/// 粒子贴图来源。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticleSource {
    /// 方块图集里的槽位号，渲染端按页表映射到纹理数组层。
    BlockTile(u16),
    /// 内置小粒子图集里的精灵。
    Sprite(ParticleSprite),
}

/// 单个活动粒子的数据。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    /// 当前世界坐标（格）。
    pub pos: [f32; 3],
    /// 上一步的世界坐标（格）。
    pub prev_pos: [f32; 3],
    /// 当前速度（格每秒）。
    pub vel: [f32; 3],
    /// 已存在秒数。
    pub age: f32,
    /// 总寿命秒数；等于 0 表示空槽或已过期。
    pub max_life: f32,
    /// 出生时的半边长（格）。
    pub size: f32,
    /// 到期时的半边长（格）。
    pub end_size: f32,
    /// 颜色与不透明度（sRGB/显示空间，`0..=1`）。
    pub color: [f32; 4],
    /// 贴图来源。
    pub source: ParticleSource,
    /// 重力系数，乘以 [`BASE_GRAVITY`]。负值代表上浮（气泡、烟）。
    pub gravity: f32,
    /// 线性阻力系数（每秒）。
    pub drag: f32,
    /// 是否与实心方块碰撞；落地后停住。
    pub collide: bool,
    /// 所在格的方块光（`0..=15`）。
    pub block_light: u8,
    /// 所在格的天空光（`0..=15`）。
    pub sky_light: u8,
    /// 公告板平面旋转角（弧度）。
    pub spin: f32,
    /// 采样矩形 `[u0, v0, u1, v1]`。
    pub uv: [f32; 4],
}

impl Particle {
    fn empty() -> Self {
        Self {
            pos: [0.0; 3],
            prev_pos: [0.0; 3],
            vel: [0.0; 3],
            age: 0.0,
            max_life: 0.0,
            size: 0.0,
            end_size: 0.0,
            color: [1.0; 4],
            source: ParticleSource::Sprite(ParticleSprite::Dust),
            gravity: 0.0,
            drag: 0.0,
            collide: false,
            block_light: 0,
            sky_light: 15,
            spin: 0.0,
            uv: [0.0, 0.0, 1.0, 1.0],
        }
    }

    /// 归一化寿命进度（`0..=1`）。
    pub fn life_t(&self) -> f32 {
        if self.max_life <= 0.0 {
            1.0
        } else {
            (self.age / self.max_life).clamp(0.0, 1.0)
        }
    }

    /// 当前渲染半边长（格）。
    pub fn current_size(&self) -> f32 {
        self.size + (self.end_size - self.size) * self.life_t()
    }

    /// 当前渲染颜色（末尾平滑淡出）。
    pub fn current_color(&self) -> [f32; 4] {
        let t = self.life_t();
        [
            self.color[0],
            self.color[1],
            self.color[2],
            self.color[3] * (1.0 - t * t),
        ]
    }

    fn is_alive(&self) -> bool {
        self.max_life > 0.0 && self.age < self.max_life
    }
}

/// 固定容量环形缓冲粒子模拟系统。
#[derive(Clone, Debug)]
pub struct ParticleSystem {
    slots: Vec<Particle>,
    head: usize,
    active: usize,
    rng: ParticleRng,
    level: ParticleLevel,
}

impl Default for ParticleSystem {
    fn default() -> Self {
        Self::new(DEFAULT_CAPACITY, 0x5041_5254_4943_4c45)
    }
}

impl ParticleSystem {
    /// 创建指定容量与随机种子的粒子系统；运行期绝不扩容。
    pub fn new(capacity: usize, seed: u64) -> Self {
        Self {
            slots: vec![Particle::empty(); capacity.max(1)],
            head: 0,
            active: 0,
            rng: ParticleRng::new(seed),
            level: ParticleLevel::All,
        }
    }

    /// 用默认容量 [`DEFAULT_CAPACITY`] 与给定种子创建。
    pub fn with_seed(seed: u64) -> Self {
        Self::new(DEFAULT_CAPACITY, seed)
    }

    /// 固定容量上限。
    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    /// 当前活动粒子数。
    pub fn active_count(&self) -> usize {
        self.active
    }

    /// 当前档位。
    pub fn level(&self) -> ParticleLevel {
        self.level
    }

    /// 更新档位；设为 [`ParticleLevel::Off`] 时立即清空全部粒子。
    pub fn set_level(&mut self, level: ParticleLevel) {
        self.level = level;
        if level == ParticleLevel::Off {
            self.clear();
        }
    }

    /// 立即清空所有粒子（切换世界、返回标题或关闭粒子时用）。
    pub fn clear(&mut self) {
        for slot in &mut self.slots {
            slot.max_life = 0.0;
        }
        self.head = 0;
        self.active = 0;
    }

    /// 按发射器描述生成粒子；容量满时覆盖最旧槽位。
    pub fn emit(&mut self, spec: &EmitterSpec) {
        let count = spec.scaled_count(self.level);
        for _ in 0..count {
            let p = spec.spawn(&mut self.rng);
            self.push(p);
        }
    }

    /// 写入单个粒子；容量满时覆盖最旧槽位。
    pub fn push(&mut self, p: Particle) {
        if self.level == ParticleLevel::Off || p.max_life <= 0.0 {
            return;
        }
        let slot = &mut self.slots[self.head];
        if !slot.is_alive() {
            self.active += 1;
        }
        *slot = p;
        self.head = (self.head + 1) % self.slots.len();
    }

    /// 发射受击红色小火花（预留给生物受击系统复用）。
    pub fn emit_hit_sparks(&mut self, at: [f32; 3]) {
        self.emit(&hit_spark(at));
    }

    /// 发射死亡烟团（预留给生物死亡系统复用）。
    pub fn emit_death_smoke(&mut self, at: [f32; 3]) {
        self.emit(&death_smoke(at));
    }

    /// 推进所有活动粒子 `dt` 秒，更新碰撞与光照。
    pub fn step(
        &mut self,
        dt: f32,
        solid: impl Fn([i32; 3]) -> bool,
        light: impl Fn([i32; 3]) -> (u8, u8),
    ) {
        if self.active == 0 || self.level == ParticleLevel::Off || !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let dt = dt.min(MAX_STEP_DT);
        let mut alive = 0usize;
        for p in &mut self.slots {
            if !p.is_alive() {
                continue;
            }
            if spec::advance_particle(p, dt, &solid, &light) {
                alive += 1;
            }
        }
        self.active = alive;
    }

    /// 遍历当前活动粒子。
    pub fn active(&self) -> impl Iterator<Item = &Particle> {
        self.slots.iter().filter(|p| p.is_alive())
    }

    /// 将活动粒子快照写入复用缓冲（`Off` 档位返回空）。
    pub fn collect_into(&self, out: &mut Vec<Particle>) {
        out.clear();
        if self.level == ParticleLevel::Off || self.active == 0 {
            return;
        }
        out.extend(self.active().copied());
    }
}
