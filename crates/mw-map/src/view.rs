//! 视口：地图像素与世界坐标的换算。

/// 以 `center` 为中心的一块地图，一个像素对应 `scale` 个方块。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// 视口中心的世界坐标 (x, z)。
    pub center: (f32, f32),
    /// 每像素的方块数，越小越放大。
    pub scale: f32,
    /// 视口像素尺寸 (宽, 高)。
    pub size: (u32, u32),
}

/// 可选的缩放档，每像素方块数。
pub const SCALES: [f32; 6] = [0.5, 1.0, 2.0, 4.0, 8.0, 16.0];

impl Viewport {
    /// 按中心、缩放与像素尺寸创建视口。
    pub fn new(center: (f32, f32), scale: f32, size: (u32, u32)) -> Self {
        Self {
            center,
            scale,
            size,
        }
    }

    /// 世界坐标 → 像素（可能在画面外）。
    pub fn to_pixel(&self, x: f32, z: f32) -> (f32, f32) {
        (
            (x - self.center.0) / self.scale + self.size.0 as f32 / 2.0,
            (z - self.center.1) / self.scale + self.size.1 as f32 / 2.0,
        )
    }

    /// 像素 → 世界坐标。
    pub fn to_world(&self, px: f32, py: f32) -> (f32, f32) {
        (
            self.center.0 + (px - self.size.0 as f32 / 2.0) * self.scale,
            self.center.1 + (py - self.size.1 as f32 / 2.0) * self.scale,
        )
    }

    /// 屏幕点 (px, py) 是否落在视口内。
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= 0.0 && py >= 0.0 && px < self.size.0 as f32 && py < self.size.1 as f32
    }

    /// 放大（`steps` 为正）或缩小（为负）若干档，返回新的缩放值。
    pub fn zoomed(scale: f32, steps: i32) -> f32 {
        let at = SCALES
            .iter()
            .position(|s| (s - scale).abs() < 1e-3)
            .unwrap_or(1) as i32;
        SCALES[(at - steps).clamp(0, SCALES.len() as i32 - 1) as usize]
    }
}
