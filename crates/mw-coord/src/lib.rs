//! 世界格子坐标的统一类型、水平上限和读写格式。
//!
//! [`Coord`] 是世界里一根轴上的格子（或区块）坐标。默认 32 位，打开特性 `wide` 后是 64 位，
//! 水平方向可到 [`WORLD_LIMIT`]。换好写法的包两种宽度都要能编译，写法如下：
//!
//! - 世界坐标用 [`Coord`] 或 `[Coord; 3]`；区块内局部坐标、方块间的相对位移、半径仍用 `i32`。
//! - 坐标加位移用 [`shift`] 或先经 [`coord`] 加宽；两个坐标相减得位移用 [`delta`]。
//! - 不要对坐标写 `as i32`、`as u32`；写进字节用 [`put`]、[`take`]。
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod bytes;

pub use bytes::{fixed_at, put, put3, put_fixed, take, take3, BadCoord, LEN};

/// 世界里一根轴上的格子或区块坐标。
#[cfg(feature = "wide")]
pub type Coord = i64;
/// 世界里一根轴上的格子或区块坐标。
#[cfg(not(feature = "wide"))]
pub type Coord = i32;

/// 坐标是不是 64 位。存档和协议的版本号按它区分，翻转后读不了旧格式就明说，而不是读乱。
pub const WIDE: bool = cfg!(feature = "wide");

/// 水平方向唯一的世界边界上限（单位：格）。
pub const WORLD_LIMIT: i64 = 100_000_000_000;

/// 当前坐标宽度下实际生效的水平边界绝对值上限（单位：格）：[`WORLD_LIMIT`] 与类型能表示的范围取小。
pub const HORIZONTAL_LIMIT: i64 = if (Coord::MAX as i64) < WORLD_LIMIT {
    Coord::MAX as i64
} else {
    WORLD_LIMIT
};

/// 把局部坐标、位移或常量加宽成世界坐标，任何取值都不丢失。
#[inline]
pub const fn coord(v: i32) -> Coord {
    v as Coord
}

/// 三根轴一起 [`coord`]。
#[inline]
pub const fn coord3(v: [i32; 3]) -> [Coord; 3] {
    [coord(v[0]), coord(v[1]), coord(v[2])]
}

/// 坐标平移 `d` 格。
#[inline]
pub const fn shift(p: [Coord; 3], d: [i32; 3]) -> [Coord; 3] {
    [p[0] + coord(d[0]), p[1] + coord(d[1]), p[2] + coord(d[2])]
}

/// 从 `from` 到 `to` 的位移。相距超出 `i32` 时夹到两端，调用方拿它比远近仍然成立。
#[inline]
pub const fn delta(to: Coord, from: Coord) -> i32 {
    let d = (to as i64).saturating_sub(from as i64);
    if d > i32::MAX as i64 {
        i32::MAX
    } else if d < i32::MIN as i64 {
        i32::MIN
    } else {
        d as i32
    }
}

/// 三根轴一起 [`delta`]。
#[inline]
pub const fn delta3(to: [Coord; 3], from: [Coord; 3]) -> [i32; 3] {
    [
        delta(to[0], from[0]),
        delta(to[1], from[1]),
        delta(to[2], from[2]),
    ]
}

/// 64 位整数转成坐标；类型装不下时返回 `None`。
#[inline]
pub const fn from_i64(v: i64) -> Option<Coord> {
    if v < Coord::MIN as i64 || v > Coord::MAX as i64 {
        None
    } else {
        Some(v as Coord)
    }
}

/// 双精度位置向下取整成格子坐标；非有限值或超出 [`HORIZONTAL_LIMIT`] 时返回 `None`。
pub fn floor(v: f64) -> Option<Coord> {
    let f = v.floor();
    if !f.is_finite() || f.abs() > HORIZONTAL_LIMIT as f64 {
        return None;
    }
    from_i64(f as i64)
}

/// 平方距离用的一根轴：差的平方，封顶在 `i64::MAX / 4`，三根轴相加不溢出。
#[inline]
pub const fn gap_sq(a: Coord, b: Coord) -> i64 {
    const CAP: u64 = (i64::MAX / 4) as u64;
    let d = (a as i64).abs_diff(b as i64);
    let sq = d.saturating_mul(d);
    if sq > CAP {
        CAP as i64
    } else {
        sq as i64
    }
}

/// 两点平方距离，远到溢出时封顶。
#[inline]
pub const fn dist_sq(a: [Coord; 3], b: [Coord; 3]) -> i64 {
    gap_sq(a[0], b[0]) + gap_sq(a[1], b[1]) + gap_sq(a[2], b[2])
}

/// 把坐标压成 32 位供散列用。`i32` 范围内就是原来的低 32 位，更远处把高位也搅进来，图案不会每 2³² 格重复。
#[inline]
pub const fn hash_bits(v: Coord) -> u32 {
    let v = v as i64;
    let high = (v.wrapping_sub(v as i32 as i64) >> 32) as u32;
    v as u32 ^ high.wrapping_mul(0x9E37_79B1).rotate_left(13)
}
