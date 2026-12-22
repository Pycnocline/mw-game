//! 选区包围盒、六向枚举与选区变换。
//!
//! 朝向约定与游戏视角一致：北为 `-Z`、南为 `+Z`、东为 `+X`、西为 `-X`、上为 `+Y`、下为 `-Y`。

use mw_world::BlockPos;

/// 轴对齐的闭区间体素选区 `[min, max]`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    /// 最小角（含）。
    pub min: BlockPos,
    /// 最大角（含）。
    pub max: BlockPos,
}

impl Region {
    /// 由任意两个对角点构造规范化选区。
    pub fn from_corners(a: BlockPos, b: BlockPos) -> Self {
        Self {
            min: BlockPos::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)),
            max: BlockPos::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z)),
        }
    }

    /// 选区在 `[x, y, z]` 三轴上的格数（含端点）。
    pub fn size(&self) -> [u32; 3] {
        let span = |lo: i32, hi: i32| -> u32 {
            let d = i64::from(hi) - i64::from(lo) + 1;
            u32::try_from(d.max(0)).unwrap_or(u32::MAX)
        };
        [
            span(self.min.x, self.max.x),
            span(self.min.y, self.max.y),
            span(self.min.z, self.max.z),
        ]
    }

    /// 选区包含的总格数，饱和乘法防溢出。
    pub fn volume(&self) -> u64 {
        let [sx, sy, sz] = self.size();
        u64::from(sx)
            .saturating_mul(u64::from(sy))
            .saturating_mul(u64::from(sz))
    }

    /// 判断坐标是否落在选区内（含边界）。
    pub fn contains(&self, pos: BlockPos) -> bool {
        pos.x >= self.min.x
            && pos.x <= self.max.x
            && pos.y >= self.min.y
            && pos.y <= self.max.y
            && pos.z >= self.min.z
            && pos.z <= self.max.z
    }

    /// 按确定性 `y -> z -> x` 升序遍历选区内所有坐标。
    pub fn iter_cells(&self) -> impl Iterator<Item = BlockPos> + '_ {
        let (x0, x1) = (self.min.x, self.max.x);
        let (y0, y1) = (self.min.y, self.max.y);
        let (z0, z1) = (self.min.z, self.max.z);
        (y0..=y1).flat_map(move |y| {
            (z0..=z1).flat_map(move |z| (x0..=x1).map(move |x| BlockPos::new(x, y, z)))
        })
    }
}

/// 六个基本方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    /// 北（`-Z`）。
    North,
    /// 南（`+Z`）。
    South,
    /// 东（`+X`）。
    East,
    /// 西（`-X`）。
    West,
    /// 上（`+Y`）。
    Up,
    /// 下（`-Y`）。
    Down,
}

impl Direction {
    /// 单位步进向量 `[dx, dy, dz]`。
    pub const fn step(self) -> [i32; 3] {
        match self {
            Self::North => [0, 0, -1],
            Self::South => [0, 0, 1],
            Self::East => [1, 0, 0],
            Self::West => [-1, 0, 0],
            Self::Up => [0, 1, 0],
            Self::Down => [0, -1, 0],
        }
    }

    /// 由视角偏航与俯仰（弧度）选取主朝向。
    ///
    /// 约定与 `mw_player::Look` 相同：`yaw = 0` 朝北（`-Z`）并顺时针增向东（`+X`），
    /// `pitch > 0` 朝上（`+Y`）。
    pub fn from_yaw_pitch(yaw: f32, pitch: f32) -> Self {
        let (s, c) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let (vx, vy, vz) = (s * cp, sp, -c * cp);
        let (ax, ay, az) = (vx.abs(), vy.abs(), vz.abs());
        if ay >= ax && ay >= az {
            if vy >= 0.0 {
                Self::Up
            } else {
                Self::Down
            }
        } else if ax >= az {
            if vx >= 0.0 {
                Self::East
            } else {
                Self::West
            }
        } else if vz >= 0.0 {
            Self::South
        } else {
            Self::North
        }
    }

    /// 解析方向关键词，支持中英文简写与全称（ASCII 不区分大小写）。
    pub fn parse(word: &str) -> Option<Self> {
        let w = word.trim();
        match w.to_ascii_lowercase().as_str() {
            "n" | "north" | "北" => Some(Self::North),
            "s" | "south" | "南" => Some(Self::South),
            "e" | "east" | "东" => Some(Self::East),
            "w" | "west" | "西" => Some(Self::West),
            "u" | "up" | "上" => Some(Self::Up),
            "d" | "down" | "下" => Some(Self::Down),
            _ => None,
        }
    }
}

/// 沿 `dir` 方向外扩选区边界 `amount` 格；负值会向内收缩但不翻转。
pub fn expand(a: BlockPos, b: BlockPos, amount: i32, dir: Direction) -> (BlockPos, BlockPos) {
    let mut r = Region::from_corners(a, b);
    let d = i64::from(amount);
    match dir {
        Direction::East => r.max.x = clamp_i32(i64::from(r.max.x) + d, i64::from(r.min.x)),
        Direction::West => r.min.x = clamp_i32_hi(i64::from(r.min.x) - d, i64::from(r.max.x)),
        Direction::Up => r.max.y = clamp_i32(i64::from(r.max.y) + d, i64::from(r.min.y)),
        Direction::Down => r.min.y = clamp_i32_hi(i64::from(r.min.y) - d, i64::from(r.max.y)),
        Direction::South => r.max.z = clamp_i32(i64::from(r.max.z) + d, i64::from(r.min.z)),
        Direction::North => r.min.z = clamp_i32_hi(i64::from(r.min.z) - d, i64::from(r.max.z)),
    }
    (r.min, r.max)
}

/// 将 `dir` 的相反侧边界向 `dir` 方向收缩 `amount` 格；过度收缩时钳制在 `dir` 边界。
pub fn contract(a: BlockPos, b: BlockPos, amount: i32, dir: Direction) -> (BlockPos, BlockPos) {
    let mut r = Region::from_corners(a, b);
    let d = i64::from(amount);
    match dir {
        Direction::East => r.min.x = clamp_i32_hi(i64::from(r.min.x) + d, i64::from(r.max.x)),
        Direction::West => r.max.x = clamp_i32(i64::from(r.max.x) - d, i64::from(r.min.x)),
        Direction::Up => r.min.y = clamp_i32_hi(i64::from(r.min.y) + d, i64::from(r.max.y)),
        Direction::Down => r.max.y = clamp_i32(i64::from(r.max.y) - d, i64::from(r.min.y)),
        Direction::South => r.min.z = clamp_i32_hi(i64::from(r.min.z) + d, i64::from(r.max.z)),
        Direction::North => r.max.z = clamp_i32(i64::from(r.max.z) - d, i64::from(r.min.z)),
    }
    (r.min, r.max)
}

/// 将整个选区沿 `dir` 平移 `amount` 格，采用饱和加减。
pub fn shift(a: BlockPos, b: BlockPos, amount: i32, dir: Direction) -> (BlockPos, BlockPos) {
    let r = Region::from_corners(a, b);
    let [sx, sy, sz] = dir.step();
    let d = i64::from(amount);
    let dx = i64::from(sx) * d;
    let dy = i64::from(sy) * d;
    let dz = i64::from(sz) * d;
    let min = BlockPos::new(
        sat_i32(i64::from(r.min.x) + dx),
        sat_i32(i64::from(r.min.y) + dy),
        sat_i32(i64::from(r.min.z) + dz),
    );
    let max = BlockPos::new(
        sat_i32(i64::from(r.max.x) + dx),
        sat_i32(i64::from(r.max.y) + dy),
        sat_i32(i64::from(r.max.z) + dz),
    );
    (min, max)
}

/// 各轴两端同时向内收缩 `amount` 格；`horiz_only` 为真时只收缩 X 与 Z。
///
/// 过度收缩时两端会收束到中点而不翻转；负值等价于向外扩张。
pub fn inset(a: BlockPos, b: BlockPos, amount: i32, horiz_only: bool) -> (BlockPos, BlockPos) {
    if amount < 0 {
        return outset_i64(a, b, -i64::from(amount), horiz_only);
    }
    let r = Region::from_corners(a, b);
    let d = i64::from(amount);
    let (min_x, max_x) = shrink_axis(r.min.x, r.max.x, d);
    let (min_z, max_z) = shrink_axis(r.min.z, r.max.z, d);
    let (min_y, max_y) = if horiz_only {
        (r.min.y, r.max.y)
    } else {
        shrink_axis(r.min.y, r.max.y, d)
    };
    (
        BlockPos::new(min_x, min_y, min_z),
        BlockPos::new(max_x, max_y, max_z),
    )
}

/// 各轴两端同时向外扩张 `amount` 格；`horiz_only` 为真时只扩张 X 与 Z。
///
/// 负值等价于向内收缩。
pub fn outset(a: BlockPos, b: BlockPos, amount: i32, horiz_only: bool) -> (BlockPos, BlockPos) {
    if amount < 0 {
        let d = (-i64::from(amount)).min(i64::from(i32::MAX));
        return inset(a, b, d as i32, horiz_only);
    }
    outset_i64(a, b, i64::from(amount), horiz_only)
}

fn outset_i64(a: BlockPos, b: BlockPos, d: i64, horiz_only: bool) -> (BlockPos, BlockPos) {
    let r = Region::from_corners(a, b);
    let min_x = sat_i32(i64::from(r.min.x) - d);
    let max_x = sat_i32(i64::from(r.max.x) + d);
    let min_z = sat_i32(i64::from(r.min.z) - d);
    let max_z = sat_i32(i64::from(r.max.z) + d);
    let (min_y, max_y) = if horiz_only {
        (r.min.y, r.max.y)
    } else {
        (
            sat_i32(i64::from(r.min.y) - d),
            sat_i32(i64::from(r.max.y) + d),
        )
    };
    (
        BlockPos::new(min_x, min_y, min_z),
        BlockPos::new(max_x, max_y, max_z),
    )
}

fn shrink_axis(lo: i32, hi: i32, d: i64) -> (i32, i32) {
    let (lo64, hi64) = (i64::from(lo), i64::from(hi));
    let nlo = lo64 + d;
    let nhi = hi64 - d;
    if nlo > nhi {
        let mid = (lo64 + hi64).div_euclid(2);
        let m = sat_i32(mid);
        (m, m)
    } else {
        (sat_i32(nlo), sat_i32(nhi))
    }
}

fn sat_i32(v: i64) -> i32 {
    v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

fn clamp_i32(v: i64, lo: i64) -> i32 {
    sat_i32(v.max(lo))
}

fn clamp_i32_hi(v: i64, hi: i64) -> i32 {
    sat_i32(v.min(hi))
}
