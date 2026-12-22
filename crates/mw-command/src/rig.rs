//! 俯视镜头：绕地面上的注视点平移、旋转、缩放，在倾斜与正俯视之间切换。

use glam::{Vec2, Vec3};

/// 指挥视角的垂直视野，度。
pub const FOV_DEGREES: f32 = 50.;
/// 倾斜俯视的俯角，弧度。
pub const TILTED_PITCH: f32 = 0.96;
/// 正俯视的俯角。不取直角：朝向与竖直轴平行时镜头没有确定的上方向。
pub const TOP_PITCH: f32 = 1.55;
/// 镜头到注视点的最近距离，格。
pub const MIN_DISTANCE: f32 = 12.;
/// 镜头到注视点的最远距离，格。
pub const MAX_DISTANCE: f32 = 96.;

/// 指挥镜头。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rig {
    seat: Vec3,
    range: f32,
    focus: Vec3,
    yaw: f32,
    top: bool,
    distance: f32,
}

impl Rig {
    /// 从指挥台 `seat` 升起。注视点在水平方向离指挥台不超过 `range` 格（按方形算）。
    /// `yaw` 为 0 时朝 -Z，与玩家视角一致。
    pub fn new(seat: Vec3, yaw: f32, range: f32) -> Self {
        Self {
            seat,
            range: range.max(0.),
            focus: seat,
            yaw,
            top: false,
            distance: 36.,
        }
    }

    /// 注视点。
    pub fn focus(&self) -> Vec3 {
        self.focus
    }

    /// 是否处于正俯视。
    pub fn is_top(&self) -> bool {
        self.top
    }

    /// 镜头到注视点的距离。
    pub fn distance(&self) -> f32 {
        self.distance
    }

    /// 在地面上平移：`right` 向画面右，`ahead` 向画面上。单位是格。
    pub fn pan(&mut self, right: f32, ahead: f32) {
        let (s, c) = self.yaw.sin_cos();
        self.focus.x += c * right + s * ahead;
        self.focus.z += s * right - c * ahead;
        self.focus.x = self
            .focus
            .x
            .clamp(self.seat.x - self.range, self.seat.x + self.range);
        self.focus.z = self
            .focus
            .z
            .clamp(self.seat.z - self.range, self.seat.z + self.range);
    }

    /// 让注视点的高度贴向脚下地面 `ground`；`blend` 为 1 时立即到位。
    pub fn follow_ground(&mut self, ground: f32, blend: f32) {
        self.focus.y += (ground - self.focus.y) * blend.clamp(0., 1.);
    }

    /// 绕注视点旋转，弧度，正值向右转。
    pub fn rotate(&mut self, radians: f32) {
        self.yaw = (self.yaw + radians).rem_euclid(std::f32::consts::TAU);
    }

    /// 缩放：`steps` 为正拉近，每步一成半。
    pub fn zoom(&mut self, steps: i32) {
        let k = 0.85f32.powi(steps.clamp(-20, 20));
        self.distance = (self.distance * k).clamp(MIN_DISTANCE, MAX_DISTANCE);
    }

    /// 切换倾斜俯视与正俯视。
    pub fn toggle_top(&mut self) {
        self.top = !self.top;
    }

    /// 镜头朝向，单位向量。
    pub fn forward(&self) -> Vec3 {
        let pitch = if self.top { TOP_PITCH } else { TILTED_PITCH };
        let (s, c) = self.yaw.sin_cos();
        Vec3::new(s * pitch.cos(), -pitch.sin(), -c * pitch.cos())
    }

    /// 镜头位置。
    pub fn eye(&self) -> Vec3 {
        self.focus - self.forward() * self.distance
    }

    /// 屏幕上一点射出的方向。`cursor` 从画面左上角量起，与 `size` 单位相同；
    /// 画面尺寸为零时返回正前方。
    pub fn ray(&self, cursor: Vec2, size: Vec2) -> Vec3 {
        let forward = self.forward();
        if size.x <= 0. || size.y <= 0. {
            return forward;
        }
        let right = forward.cross(Vec3::Y).normalize();
        let up = right.cross(forward);
        let half = (FOV_DEGREES.to_radians() * 0.5).tan();
        let x = (cursor.x / size.x * 2. - 1.) * half * (size.x / size.y);
        let y = (1. - cursor.y / size.y * 2.) * half;
        (forward + right * x + up * y).normalize()
    }
}
