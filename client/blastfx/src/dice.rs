//! 只管样子的随机数，不影响游戏结果。
use glam::Vec3;

/// 一串随机数，同一个起点每次都一样。
#[derive(Clone, Debug)]
pub struct Dice(u32);

impl Dice {
    /// 从 `seed` 开始。
    pub fn new(seed: u32) -> Self {
        Self(seed)
    }

    /// 0 到 1。
    pub fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9);
        let mut h = self.0;
        h = (h ^ (h >> 16)).wrapping_mul(0x85eb_ca6b);
        h = (h ^ (h >> 13)).wrapping_mul(0xc2b2_ae35);
        ((h ^ (h >> 16)) >> 8) as f32 / 16_777_216.
    }

    /// `low` 到 `high`。
    pub fn span(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    /// 四面八方里的一个单位方向。
    pub fn way(&mut self) -> Vec3 {
        let y = self.span(-1., 1.);
        let a = self.span(0., std::f32::consts::TAU);
        let flat = (1. - y * y).max(0.).sqrt();
        Vec3::new(a.cos() * flat, y, a.sin() * flat)
    }
}
