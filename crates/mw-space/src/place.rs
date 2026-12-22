//! 摆在外层世界里的空间，以及上下空间时位置和速度的换算。
use crate::grid::Grid;
use crate::math::{add, dot, from_axes, sub};
use mw_motion::{Pose, Quat};

/// 一个会移动的东西：玩家、生物或掉落物。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mover {
    /// 位置。在空间里时是格子坐标。
    pub at: [f64; 3],
    /// 速度，格每秒。在空间里时相对脚下的表面，沿格子三个方向。
    pub velocity: [f64; 3],
}

/// 某一时刻的附着空间：格子形状加姿态。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// 格子形状。
    pub grid: Grid,
    /// 相对外层的姿态。
    pub pose: Pose,
}

impl Placed {
    /// 格子里的点在外层的位置。
    #[must_use]
    pub fn point_out(&self, p: [f64; 3]) -> [f64; 3] {
        self.pose.point_out(self.grid.bend(p))
    }

    /// 外层的点对应格子里的哪一点。
    #[must_use]
    pub fn point_in(&self, p: [f64; 3]) -> [f64; 3] {
        self.grid.unbend(self.pose.point_in(p))
    }

    /// 格子里某点处的朝向：把格子三个轴转到它们在外层的方向。
    #[must_use]
    pub fn turn_at(&self, p: [f64; 3]) -> Quat {
        self.pose.turn.then_inner(from_axes(self.grid.axes(p)))
    }

    /// 从外层进入空间。真实位置和真实速度都不变，只换表示方法。
    ///
    /// 换算有舍入，落点可能陷进方块一丝，调用方要自己往上让开。
    #[must_use]
    pub fn enter(&self, m: Mover) -> Mover {
        let at = self.point_in(m.at);
        let relative = sub(m.velocity, self.pose.surface_velocity(m.at));
        let inside = self.pose.way_in(relative);
        Mover {
            at,
            velocity: self.grid.axes(at).map(|axis| dot(axis, inside)),
        }
    }

    /// 从空间回到外层，带上空间当地的表面速度，跳下转动的环时不会忽然停住。
    #[must_use]
    pub fn leave(&self, m: Mover) -> Mover {
        let Mover {
            at: inside,
            velocity,
        } = m;
        let at = self.point_out(inside);
        let own = self.turn_at(inside).apply(velocity);
        Mover {
            at,
            velocity: add(self.pose.surface_velocity(at), own),
        }
    }
}
