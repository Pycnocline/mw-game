//! 十六个水平朝向，方向向量是整数，不用三角函数。

/// 十六向各自的 `[x, z]`，长度约 1000；下标 0 朝 +Z，按 +X 方向递增。
const DIRS: [[i64; 2]; 16] = [
    [0, 1000],
    [383, 924],
    [707, 707],
    [924, 383],
    [1000, 0],
    [924, -383],
    [707, -707],
    [383, -924],
    [0, -1000],
    [-383, -924],
    [-707, -707],
    [-924, -383],
    [-1000, 0],
    [-924, 383],
    [-707, 707],
    [-383, 924],
];

/// 相邻两个朝向之间的角度，毫度。
const SECTOR_MDEG: i32 = 22_500;

/// 一个水平朝向，取值 0 至 15。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Heading(u8);

impl Heading {
    /// 按序号取朝向，超出的绕回。
    pub fn new(index: i64) -> Self {
        Self(index.rem_euclid(16) as u8)
    }

    /// 与毫度朝向最接近的一个。
    pub fn from_yaw(yaw_mdeg: i32) -> Self {
        Self::new(i64::from(
            (yaw_mdeg.rem_euclid(360_000) + SECTOR_MDEG / 2) / SECTOR_MDEG,
        ))
    }

    /// 毫度朝向，`[0, 360000)`。
    pub fn yaw_mdeg(self) -> i32 {
        i32::from(self.0) * SECTOR_MDEG
    }

    /// `[x, z]` 方向，长度约 1000。
    pub fn dir(self) -> [i64; 2] {
        DIRS[usize::from(self.0)]
    }

    /// 顺着序号转 `by` 格。
    pub fn turned(self, by: i64) -> Self {
        Self::new(i64::from(self.0) + by)
    }

    /// 转到 `other` 最少要几格，带方向，`[-8, 7]`。
    pub fn delta(self, other: Self) -> i64 {
        (i64::from(other.0) - i64::from(self.0) + 8).rem_euclid(16) - 8
    }
}

/// 指向偏移 `(dx, dz)` 的朝向；偏移为零时返回 `None`。
pub fn heading_of(dx: i64, dz: i64) -> Option<Heading> {
    if dx == 0 && dz == 0 {
        return None;
    }
    (0..16)
        .map(Heading::new)
        .max_by_key(|h| dx * h.dir()[0] + dz * h.dir()[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaw_and_offsets_agree() {
        assert_eq!(heading_of(0, 5), Some(Heading::new(0)));
        assert_eq!(heading_of(5, 0), Some(Heading::new(4)));
        assert_eq!(heading_of(-3, -3), Some(Heading::new(10)));
        assert_eq!(heading_of(0, 0), None);
        assert_eq!(Heading::from_yaw(90_000), Heading::new(4));
        assert_eq!(Heading::from_yaw(359_000), Heading::new(0));
        assert_eq!(Heading::new(15).delta(Heading::new(1)), 2);
        assert_eq!(Heading::new(1).delta(Heading::new(15)), -2);
    }
}
