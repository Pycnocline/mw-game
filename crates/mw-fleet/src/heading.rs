//! 车头朝哪，以及空间坐标和物理坐标之间差的那个直角。
use mw_motion::{Pose, Quat};
use mw_vehicle::Cell3;
use std::f64::consts::FRAC_PI_2;

/// 车头朝世界的哪个方向。物理那边车头总是 -z，差几个直角记在这里。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Heading {
    /// 朝 -z。
    #[default]
    North,
    /// 朝 +x。
    East,
    /// 朝 +z。
    South,
    /// 朝 -x。
    West,
}

impl Heading {
    pub(crate) const ALL: [Self; 4] = [Self::North, Self::East, Self::South, Self::West];

    /// 离这个水平方向最近的朝向。
    #[must_use]
    pub fn toward(x: f32, z: f32) -> Self {
        match (x.abs() > z.abs(), x > 0.0, z > 0.0) {
            (true, true, _) => Self::East,
            (true, false, _) => Self::West,
            (false, _, true) => Self::South,
            (false, _, false) => Self::North,
        }
    }

    /// 朝这个方向走一格，水平的两个分量。
    #[must_use]
    pub fn way(self) -> [i32; 2] {
        [[0, -1], [1, 0], [0, 1], [-1, 0]][self as usize]
    }

    /// 存档和联机用的编号，北东南西依次 0 到 3。
    #[must_use]
    pub fn code(self) -> u8 {
        self as u8
    }

    /// 从编号换回来，不认识的返回 `None`。
    #[must_use]
    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.get(usize::from(code)).copied()
    }

    /// 绕竖直轴转过几个直角后，一格落在哪一格。`North` 不动，`East` 把 +x 转到 -z。
    pub(crate) fn turn(self, [x, y, z]: Cell3) -> Cell3 {
        match self {
            Self::North => [x, y, z],
            Self::East => [z, y, -x - 1],
            Self::South => [-x - 1, y, -z - 1],
            Self::West => [-z - 1, y, x],
        }
    }

    /// 转回去。
    pub(crate) fn back(self, c: Cell3) -> Cell3 {
        self.opposite().turn(c)
    }

    /// 物理坐标里的一个方向，换到空间坐标。
    pub(crate) fn back_way(self, way: [f64; 3]) -> [f64; 3] {
        self.opposite().quat().apply(way)
    }

    fn opposite(self) -> Self {
        Self::ALL[(4 - self as usize) % 4]
    }

    fn quat(self) -> Quat {
        Quat::about([0.0, 1.0, 0.0], f64::from(self.code()) * FRAC_PI_2)
    }

    /// 物理的姿态换成空间的姿态。
    pub(crate) fn to_space(self, grid: &Pose) -> Pose {
        grid.carry(&rest(self.quat()))
    }

    /// 物理格子摆在空间坐标里的姿态。
    pub(crate) fn opposite_rest(self) -> Pose {
        rest(self.opposite().quat())
    }

    /// 空间的姿态换成物理的姿态。
    pub(crate) fn to_grid(self, space: &Pose) -> Pose {
        space.carry(&self.opposite_rest())
    }
}

/// 停在原点、只有朝向的姿态。
pub(crate) fn rest(turn: Quat) -> Pose {
    Pose {
        at: [0.0; 3],
        turn,
        velocity: [0.0; 3],
        spin: [0.0; 3],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_and_points_turn_alike() {
        for h in Heading::ALL {
            let c = [3, -2, 5];
            let mid = |c: Cell3| c.map(|v| f64::from(v) + 0.5);
            let p = h.quat().apply(mid(c));
            for (a, b) in p.iter().zip(mid(h.turn(c))) {
                assert!((a - b).abs() < 1e-9, "{h:?}");
            }
            assert_eq!(h.back(h.turn(c)), c);
        }
        // 车头方向的一格转过去以后在 -z。
        assert_eq!(Heading::toward(1.0, 0.2).turn([4, 0, 0]), [0, 0, -5]);
        assert_eq!(Heading::toward(-1.0, 0.2).turn([-5, 0, 0]), [-1, 0, -5]);
        assert_eq!(Heading::toward(0.1, 1.0).turn([0, 0, 4]), [-1, 0, -5]);
    }
}
