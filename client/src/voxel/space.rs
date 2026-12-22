//! 会动的方块格子在世界里的摆放。格子里的方块和网格都不变，动的只有这里的位置和朝向。
use super::CHUNK;
use glam::{DMat4, DQuat, DVec3, Mat4, Vec3};

/// 一个会动的格子的编号，由放置它的一方分配。静止的世界没有编号。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpaceId(pub u32);

/// 格子原点在世界里的位置和格子的朝向。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub at: DVec3,
    /// 单位四元数。
    pub turn: DQuat,
}

impl Placement {
    /// 与世界重合。
    pub const REST: Self = Self {
        at: DVec3::ZERO,
        turn: DQuat::IDENTITY,
    };

    /// 格子坐标到世界坐标。
    #[must_use]
    pub fn matrix(&self) -> Mat4 {
        DMat4::from_rotation_translation(self.turn, self.at).as_mat4()
    }

    /// 世界里的点在格子里的坐标。
    #[must_use]
    pub fn point_in(&self, p: Vec3) -> Vec3 {
        (self.turn.inverse() * (p.as_dvec3() - self.at)).as_vec3()
    }

    /// 世界里的方向在格子里的方向。
    #[must_use]
    pub fn way_in(&self, d: Vec3) -> Vec3 {
        (self.turn.inverse() * d.as_dvec3()).as_vec3()
    }

    /// 摆放从 `self` 变成 `next` 时，`bounds` 里的点最多移动多少格。只会高估。
    #[must_use]
    pub fn travel(&self, next: &Self, bounds: &Bounds) -> f64 {
        let centre = bounds.centre().as_dvec3();
        let place = |p: &Self| p.at + p.turn * centre;
        let angle = self.turn.angle_between(next.turn);
        place(self).distance(place(next)) + angle * f64::from(bounds.radius())
    }
}

/// 格子弯成的大环：环心在格子原点，轴朝格子的 z。法线编号从
/// [`RING_FIRST`](super::vertex::RING_FIRST) 起的面，方向按顶点在环上的位置算，要用到它。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RingBend {
    /// 环心到截面中心线多远。
    pub radius: f32,
    /// 平直的甲板半宽，再往外就是圆角。
    pub deck_half: f32,
    /// 独立的大环整座都在，比地形晚得多才融进天色。属于某座建筑的环要和建筑一起淡出，
    /// 否则建筑淡没了，环上会留下一块块天色的缺口。
    pub lofty: bool,
}

impl RingBend {
    /// 独立的大环在多少倍远的地方才和地形一样融进天色。地形的雾用来遮住加载边缘，环是整座
    /// 都在的，站在一头要看得清另一头。
    pub const CLEAR: f32 = 4.;
}

/// 格子里有网格的区块占的范围，格子坐标。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: Vec3,
    pub max: Vec3,
}

impl Bounds {
    /// 包住这些区块；一个都没有时返回 `None`。
    pub fn of_chunks<'a>(keys: impl IntoIterator<Item = &'a [i32; 3]>) -> Option<Self> {
        keys.into_iter()
            .map(|k| Vec3::from(k.map(|v| (v * CHUNK) as f32)))
            .fold(None, |all: Option<Self>, min| {
                let max = min + CHUNK as f32;
                Some(all.map_or(Self { min, max }, |a| Self {
                    min: a.min.min(min),
                    max: a.max.max(max),
                }))
            })
    }

    #[must_use]
    pub fn centre(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }

    /// 外接球的半径。
    #[must_use]
    pub fn radius(&self) -> f32 {
        self.min.distance(self.max) * 0.5
    }

    /// 点到这个范围的距离，在里面时是 0。
    #[must_use]
    pub fn distance(&self, p: Vec3) -> f32 {
        p.distance(p.clamp(self.min, self.max))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::FRAC_PI_2;

    #[test]
    fn points_go_in_and_out_and_directions_ignore_the_position() {
        let p = Placement {
            at: DVec3::new(100., 64., -20.),
            turn: DQuat::from_rotation_y(FRAC_PI_2),
        };
        // 绕 y 转四分之一圈：格子的 x 轴朝世界的 -z。
        let out = p.matrix().transform_point3(Vec3::X * 3.);
        assert!(out.distance(Vec3::new(100., 64., -23.)) < 1e-4, "{out}");
        assert!(p.point_in(out).distance(Vec3::X * 3.) < 1e-4);
        assert!(p.way_in(Vec3::NEG_Z).distance(Vec3::X) < 1e-6);
    }

    #[test]
    fn travel_is_never_less_than_any_point_moves() {
        let keys = [[-5, 0, 0], [4, 1, -1]];
        let bounds = Bounds::of_chunks(&keys).unwrap();
        assert_eq!(bounds.min, Vec3::new(-80., 0., -16.));
        assert_eq!(bounds.max, Vec3::new(80., 32., 16.));
        let a = Placement {
            at: DVec3::new(5., 6., 7.),
            turn: DQuat::from_rotation_z(0.2),
        };
        let b = Placement {
            at: DVec3::new(5.5, 6., 6.),
            turn: DQuat::from_rotation_z(0.21) * DQuat::from_rotation_x(0.03),
        };
        let most = a.travel(&b, &bounds);
        for i in 0..8 {
            let pick = |bit: usize, lo: f32, hi: f32| if i >> bit & 1 == 0 { lo } else { hi };
            let p = Vec3::new(
                pick(0, bounds.min.x, bounds.max.x),
                pick(1, bounds.min.y, bounds.max.y),
                pick(2, bounds.min.z, bounds.max.z),
            )
            .as_dvec3();
            let moved = (a.at + a.turn * p).distance(b.at + b.turn * p);
            assert!(moved <= most, "{p}: {moved} > {most}");
        }
        assert!(a.travel(&a, &bounds) < 1e-6);
        assert_eq!(Bounds::of_chunks(&[]), None);
        assert_eq!(bounds.distance(Vec3::new(90., 10., 0.)), 10.);
        assert_eq!(bounds.distance(Vec3::ZERO), 0.);
    }
}
