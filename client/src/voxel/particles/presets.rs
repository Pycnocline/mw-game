//! 常用粒子发射器预设：挖掘、破坏、爆炸、水花、气泡、进食、受击与死亡。

use super::{EmitterShape, EmitterSpec, ParticleSource, ParticleSprite};

/// 破坏方块时的碎屑爆发（16–32 片）。
pub fn block_break(origin: [f32; 3], tile: u16, count: u32) -> EmitterSpec {
    EmitterSpec {
        origin,
        shape: EmitterShape::Box([0.38, 0.38, 0.38]),
        count: count.clamp(16, 32),
        vel_min: [-2.4, 0.6, -2.4],
        vel_max: [2.4, 3.6, 2.4],
        life_min: 0.45,
        life_max: 0.95,
        size_min: 0.055,
        size_max: 0.11,
        end_size_scale: 0.65,
        color: [1.0, 1.0, 1.0, 1.0],
        source: ParticleSource::BlockTile(tile),
        gravity: 1.4,
        drag: 1.2,
        collide: true,
        uv_chip: true,
    }
}

/// 挖掘过程中掉落的零星碎屑。
pub fn block_dig(origin: [f32; 3], tile: u16) -> EmitterSpec {
    EmitterSpec {
        count: 2,
        vel_min: [-1.4, 0.4, -1.4],
        vel_max: [1.4, 2.0, 1.4],
        life_min: 0.25,
        life_max: 0.55,
        size_min: 0.04,
        size_max: 0.075,
        ..block_break(origin, tile, 16)
    }
}

/// 放置方块时的轻微尘屑。
pub fn block_place(origin: [f32; 3], tile: u16) -> EmitterSpec {
    EmitterSpec {
        shape: EmitterShape::Box([0.45, 0.12, 0.45]),
        count: 6,
        vel_min: [-0.9, 0.2, -0.9],
        vel_max: [0.9, 1.0, 0.9],
        life_min: 0.25,
        life_max: 0.5,
        size_min: 0.04,
        size_max: 0.07,
        ..block_break(origin, tile, 16)
    }
}

/// 爆炸烟团。
pub fn explosion_smoke(origin: [f32; 3], scale: f32) -> EmitterSpec {
    let s = scale.clamp(0.6, 3.0);
    EmitterSpec {
        origin,
        shape: EmitterShape::Sphere(0.75 * s),
        count: (18.0 * s).round().clamp(14.0, 64.0) as u32,
        vel_min: [-2.8 * s, 0.6 * s, -2.8 * s],
        vel_max: [2.8 * s, 3.8 * s, 2.8 * s],
        life_min: 0.8,
        life_max: 1.9,
        size_min: 0.35 * s,
        size_max: 0.72 * s,
        end_size_scale: 1.85,
        color: [0.36, 0.35, 0.34, 0.88],
        source: ParticleSource::Sprite(ParticleSprite::Smoke),
        gravity: -0.22,
        drag: 1.6,
        collide: false,
        uv_chip: false,
    }
}

/// 爆炸碎屑。
pub fn explosion_debris(origin: [f32; 3], scale: f32) -> EmitterSpec {
    let s = scale.clamp(0.6, 3.0);
    EmitterSpec {
        origin,
        shape: EmitterShape::Sphere(0.45 * s),
        count: (20.0 * s).round().clamp(16.0, 64.0) as u32,
        vel_min: [-6.5 * s, 1.8 * s, -6.5 * s],
        vel_max: [6.5 * s, 8.2 * s, 6.5 * s],
        life_min: 0.55,
        life_max: 1.35,
        size_min: 0.08,
        size_max: 0.16,
        end_size_scale: 0.7,
        color: [0.55, 0.42, 0.30, 1.0],
        source: ParticleSource::Sprite(ParticleSprite::Dust),
        gravity: 1.5,
        drag: 0.8,
        collide: true,
        uv_chip: false,
    }
}

/// 入水溅起的水花。
pub fn water_splash(origin: [f32; 3], speed: f32) -> EmitterSpec {
    let s = speed.clamp(1.0, 10.0) / 4.0;
    EmitterSpec {
        origin,
        shape: EmitterShape::Box([0.35, 0.05, 0.35]),
        count: (12.0 + 10.0 * s).round().clamp(10.0, 36.0) as u32,
        vel_min: [-2.0 * s, 1.6 * s, -2.0 * s],
        vel_max: [2.0 * s, 4.2 * s, 2.0 * s],
        life_min: 0.35,
        life_max: 0.75,
        size_min: 0.06,
        size_max: 0.13,
        end_size_scale: 0.4,
        color: [0.76, 0.90, 1.0, 0.92],
        source: ParticleSource::Sprite(ParticleSprite::Splash),
        gravity: 1.35,
        drag: 0.9,
        collide: false,
        uv_chip: false,
    }
}

/// 水下口鼻处冒出的气泡。
pub fn underwater_bubble(origin: [f32; 3]) -> EmitterSpec {
    EmitterSpec {
        origin,
        shape: EmitterShape::Sphere(0.12),
        count: 2,
        vel_min: [-0.25, 0.65, -0.25],
        vel_max: [0.25, 1.25, 0.25],
        life_min: 0.55,
        life_max: 1.2,
        size_min: 0.04,
        size_max: 0.085,
        end_size_scale: 1.2,
        color: [0.85, 0.96, 1.0, 0.85],
        source: ParticleSource::Sprite(ParticleSprite::Bubble),
        gravity: -0.18,
        drag: 2.2,
        collide: false,
        uv_chip: false,
    }
}

/// 进食时从嘴前掉落的食物碎屑。
pub fn eating_crumb(origin: [f32; 3], tile: u16) -> EmitterSpec {
    EmitterSpec {
        origin,
        shape: EmitterShape::Box([0.08, 0.06, 0.08]),
        count: 3,
        vel_min: [-0.9, 0.4, -0.9],
        vel_max: [0.9, 1.4, 0.9],
        life_min: 0.25,
        life_max: 0.55,
        size_min: 0.035,
        size_max: 0.06,
        end_size_scale: 0.55,
        color: [1.0, 1.0, 1.0, 1.0],
        source: ParticleSource::BlockTile(tile),
        gravity: 1.2,
        drag: 1.0,
        collide: false,
        uv_chip: true,
    }
}

/// 生物受击红色小火花（供受击同步系统复用）。
pub fn hit_spark(origin: [f32; 3]) -> EmitterSpec {
    EmitterSpec {
        origin,
        shape: EmitterShape::Sphere(0.25),
        count: 10,
        vel_min: [-2.8, 0.8, -2.8],
        vel_max: [2.8, 3.2, 2.8],
        life_min: 0.18,
        life_max: 0.42,
        size_min: 0.045,
        size_max: 0.09,
        end_size_scale: 0.2,
        color: [0.95, 0.18, 0.16, 1.0],
        source: ParticleSource::Sprite(ParticleSprite::Spark),
        gravity: 0.9,
        drag: 2.4,
        collide: false,
        uv_chip: false,
    }
}

/// 生物死亡烟团（供死亡同步系统复用）。
pub fn death_smoke(origin: [f32; 3]) -> EmitterSpec {
    EmitterSpec {
        origin,
        shape: EmitterShape::Sphere(0.42),
        count: 16,
        vel_min: [-1.1, 0.4, -1.1],
        vel_max: [1.1, 1.8, 1.1],
        life_min: 0.5,
        life_max: 1.1,
        size_min: 0.2,
        size_max: 0.38,
        end_size_scale: 1.5,
        color: [0.88, 0.88, 0.90, 0.85],
        source: ParticleSource::Sprite(ParticleSprite::Smoke),
        gravity: -0.15,
        drag: 1.8,
        collide: false,
        uv_chip: false,
    }
}
