//! 一个物理步里载具的运动状态，和攒起来的力。
use rapier3d::prelude::{AngularInertia, RigidBody, Rotation, Vector};

/// 水面高度的取样：一个步长内在载具范围里当作平面。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Water {
    pub level: f32,
    pub near: bool,
}

/// 载具此刻的状态。力都攒在这里，最后一次交给求解器。
pub(crate) struct Frame {
    at: Vector,
    rotation: Rotation,
    pub center: Vector,
    pub velocity: Vector,
    pub spin: Vector,
    water: Water,
    lightness: f32,
    turning: AngularInertia,
    pub force: Vector,
    pub torque: Vector,
}

impl Frame {
    pub fn new(body: &RigidBody, water: Water) -> Self {
        Self {
            at: body.translation(),
            rotation: *body.rotation(),
            center: body.center_of_mass(),
            velocity: body.linvel(),
            spin: body.angvel(),
            water,
            lightness: 1.0 / body.mass().max(1e-6),
            turning: body
                .mass_properties()
                .local_mprops
                .world_inv_inertia(body.rotation()),
            force: Vector::ZERO,
            torque: Vector::ZERO,
        }
    }

    /// 格子里的点换到外面。
    pub fn out(&self, p: Vector) -> Vector {
        self.at + self.rotation * p
    }

    /// 格子里的方向换到外面。
    pub fn turn(&self, d: Vector) -> Vector {
        self.rotation * d
    }

    /// 外面某点跟着载具走的速度。
    pub fn velocity_at(&self, p: Vector) -> Vector {
        self.velocity + self.spin.cross(p - self.center)
    }

    pub fn push_at(&mut self, force: Vector, p: Vector) {
        self.force += force;
        self.torque += (p - self.center).cross(force);
    }

    /// 在 `p` 沿单位方向 `n` 推，相当于推多重的东西。
    pub fn heft(&self, p: Vector, n: Vector) -> f32 {
        let arm = (p - self.center).cross(n);
        1.0 / (self.lightness + arm.dot(self.turning * arm))
    }

    /// 最容易转的方向上，每单位力矩带来多少角加速度（取上界）。
    pub fn nimble(&self) -> f32 {
        [Vector::X, Vector::Y, Vector::Z]
            .iter()
            .map(|&a| (self.turning * a).length())
            .fold(0.0, f32::max)
    }

    pub fn near_water(&self) -> bool {
        self.water.near
    }

    /// 以这一点为中心的一格有多少没在水里，0 到 1。
    pub fn wet(&self, p: Vector) -> f32 {
        if self.water.near {
            (self.water.level - p.y + 0.5).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}
