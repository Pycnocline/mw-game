//! 世界坐标。x、z 为水平轴，y 向上。区块为 16 × 16 × 16 的立方体，向上下无限延伸。

/// 水平方向唯一的世界边界上限（单位：格）。
///
/// 后续翻转到 64 位坐标时继续复用本常量；当前 `i32` 坐标下实际生效上限见 [`HORIZONTAL_LIMIT`]。
pub const WORLD_LIMIT: i64 = 100_000_000_000;

/// 当前坐标宽度下实际生效的水平边界绝对值上限（单位：格）。
///
/// 翻转到 64 位坐标前取 `min(WORLD_LIMIT, i32::MAX)`；翻转后直接等于 [`WORLD_LIMIT`]。
pub const HORIZONTAL_LIMIT: i64 = if (i32::MAX as i64) < WORLD_LIMIT {
    i32::MAX as i64
} else {
    WORLD_LIMIT
};

/// 单精度浮点位置下可无损落入 [`HORIZONTAL_LIMIT`] 的最大水平绝对值。
///
/// `i32::MAX`（2,147,483,647）在 `f32` 中会向上舍入为 2,147,483,648；
/// 取不超过 [`HORIZONTAL_LIMIT`] 的最大可精确表示 `f32` 值（当前为 2,147,483,520.0）。
pub const HORIZONTAL_LIMIT_F32: f32 = {
    let max = HORIZONTAL_LIMIT as f64;
    let v = max as f32;
    if (v as f64) <= max {
        v
    } else {
        f32::from_bits(v.to_bits() - 1)
    }
};

/// 判断整数水平坐标 `(x, z)` 是否位于 [`HORIZONTAL_LIMIT`] 范围内。
pub const fn in_horizontal_bounds(x: i64, z: i64) -> bool {
    x >= -HORIZONTAL_LIMIT
        && x <= HORIZONTAL_LIMIT
        && z >= -HORIZONTAL_LIMIT
        && z <= HORIZONTAL_LIMIT
}

/// 判断双精度水平坐标 `(x, z)` 是否有限且位于 [`HORIZONTAL_LIMIT`] 范围内。
pub fn in_horizontal_bounds_f64(x: f64, z: f64) -> bool {
    let limit = HORIZONTAL_LIMIT as f64;
    x.is_finite() && z.is_finite() && x.abs() <= limit && z.abs() <= limit
}

/// 把单精度水平坐标限制在 `[-HORIZONTAL_LIMIT_F32, HORIZONTAL_LIMIT_F32]` 内。
/// 返回 `(限制后的坐标, 是否触碰或超出边界)`；非有限值视为越界并回到 0。
pub fn clamp_horizontal_f32(v: f32) -> (f32, bool) {
    if !v.is_finite() {
        return (0.0, true);
    }
    if v > HORIZONTAL_LIMIT_F32 {
        (HORIZONTAL_LIMIT_F32, true)
    } else if v < -HORIZONTAL_LIMIT_F32 {
        (-HORIZONTAL_LIMIT_F32, true)
    } else {
        (v, false)
    }
}

/// 判断三维单精度脚底位置是否有限且水平分量位于 [`HORIZONTAL_LIMIT_F32`] 内。
pub fn pos_in_horizontal_f32(pos: [f32; 3]) -> bool {
    pos.iter().all(|v| v.is_finite())
        && pos[0].abs() <= HORIZONTAL_LIMIT_F32
        && pos[2].abs() <= HORIZONTAL_LIMIT_F32
}

/// 把双精度世界坐标向下取整为整数格坐标；非有限或超出 `i32` / [`HORIZONTAL_LIMIT`] 时返回 `None`。
pub fn floor_to_coord(v: f64) -> Option<i32> {
    let f = v.floor();
    if !f.is_finite() || f.abs() > HORIZONTAL_LIMIT as f64 {
        return None;
    }
    if f < i32::MIN as f64 || f > i32::MAX as f64 {
        return None;
    }
    Some(f as i32)
}

/// 区块边长的二进制位数。
pub const CHUNK_BITS: u32 = 4;
/// 区块边长。
pub const CHUNK_SIZE: i32 = 1 << CHUNK_BITS;
/// 区块内方块数。
pub const CHUNK_VOLUME: usize = (CHUNK_SIZE * CHUNK_SIZE * CHUNK_SIZE) as usize;

/// 六个面。顺序固定，可作数组下标。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    /// 正 X 面，朝 +x。
    PosX,
    /// 负 X 面，朝 -x。
    NegX,
    /// 正 Y 面，朝上。
    PosY,
    /// 负 Y 面，朝下。
    NegY,
    /// 正 Z 面，朝 +z。
    PosZ,
    /// 负 Z 面，朝 -z。
    NegZ,
}

impl Face {
    /// 六个面的全部取值，次序同变体声明。
    pub const ALL: [Face; 6] = [
        Face::PosX,
        Face::NegX,
        Face::PosY,
        Face::NegY,
        Face::PosZ,
        Face::NegZ,
    ];

    /// 外法线。
    pub fn normal(self) -> [i32; 3] {
        self.axes().0
    }

    /// 法线与两个切线方向。切线满足 u × v = 法线，便于按逆时针顺序生成四边形。
    pub fn axes(self) -> ([i32; 3], [i32; 3], [i32; 3]) {
        match self {
            Face::PosX => ([1, 0, 0], [0, 1, 0], [0, 0, 1]),
            Face::NegX => ([-1, 0, 0], [0, 0, 1], [0, 1, 0]),
            Face::PosY => ([0, 1, 0], [0, 0, 1], [1, 0, 0]),
            Face::NegY => ([0, -1, 0], [1, 0, 0], [0, 0, 1]),
            Face::PosZ => ([0, 0, 1], [1, 0, 0], [0, 1, 0]),
            Face::NegZ => ([0, 0, -1], [0, 1, 0], [1, 0, 0]),
        }
    }

    /// 相对的面。
    pub fn opposite(self) -> Face {
        match self {
            Face::PosX => Face::NegX,
            Face::NegX => Face::PosX,
            Face::PosY => Face::NegY,
            Face::NegY => Face::PosY,
            Face::PosZ => Face::NegZ,
            Face::NegZ => Face::PosZ,
        }
    }
}

/// 世界方块坐标，可为负。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BlockPos {
    /// x 坐标，可为负。
    pub x: i32,
    /// y 坐标，向上为正，可为负。
    pub y: i32,
    /// z 坐标，可为负。
    pub z: i32,
}

impl BlockPos {
    /// 由三个坐标创建。
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    /// 平移 `d` 格得到的新坐标。
    pub fn offset(self, d: [i32; 3]) -> Self {
        Self::new(self.x + d[0], self.y + d[1], self.z + d[2])
    }

    /// 朝 `face` 方向相邻的一格。
    pub fn neighbor(self, face: Face) -> Self {
        self.offset(face.normal())
    }

    /// 所在区块。算术右移对负数向下取整。
    pub fn chunk(self) -> ChunkPos {
        ChunkPos::new(
            self.x >> CHUNK_BITS,
            self.y >> CHUNK_BITS,
            self.z >> CHUNK_BITS,
        )
    }

    /// 区块内局部坐标。
    pub fn local(self) -> LocalPos {
        let m = CHUNK_SIZE - 1;
        LocalPos::new((self.x & m) as u8, (self.y & m) as u8, (self.z & m) as u8)
    }
}

/// 区块坐标，单位为区块。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChunkPos {
    /// 区块 x 坐标。
    pub x: i32,
    /// 区块 y 坐标。
    pub y: i32,
    /// 区块 z 坐标。
    pub z: i32,
}

impl ChunkPos {
    /// 由三个区块坐标创建。
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    /// 区块内 (0,0,0) 方块的世界坐标。
    pub fn origin(self) -> BlockPos {
        BlockPos::new(
            self.x << CHUNK_BITS,
            self.y << CHUNK_BITS,
            self.z << CHUNK_BITS,
        )
    }

    /// 朝 `face` 方向相邻的区块。
    pub fn neighbor(self, face: Face) -> Self {
        let n = face.normal();
        Self::new(self.x + n[0], self.y + n[1], self.z + n[2])
    }

    /// 面、棱、角相邻的 26 个区块，按 y、z、x 升序。
    pub fn neighbors26(self) -> Vec<ChunkPos> {
        let mut v = Vec::with_capacity(26);
        for dy in -1..=1 {
            for dz in -1..=1 {
                for dx in -1..=1 {
                    if (dx, dy, dz) != (0, 0, 0) {
                        v.push(ChunkPos::new(self.x + dx, self.y + dy, self.z + dz));
                    }
                }
            }
        }
        v
    }

    /// 两区块坐标差的平方和，用于按远近排序。
    pub fn dist_sq(self, other: ChunkPos) -> i64 {
        let d = |a: i32, b: i32| (a as i64 - b as i64).pow(2);
        d(self.x, other.x) + d(self.y, other.y) + d(self.z, other.z)
    }
}

/// 区块内局部坐标，每轴 0..16。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LocalPos {
    /// 区块内 x 坐标，0..16。
    pub x: u8,
    /// 区块内 y 坐标，0..16。
    pub y: u8,
    /// 区块内 z 坐标，0..16。
    pub z: u8,
}

impl LocalPos {
    /// 由三个区块内坐标创建；每轴须小于 16，调试构建中检查。
    pub fn new(x: u8, y: u8, z: u8) -> Self {
        debug_assert!(
            (x as i32) < CHUNK_SIZE && (y as i32) < CHUNK_SIZE && (z as i32) < CHUNK_SIZE
        );
        Self { x, y, z }
    }

    /// 线性下标，y 为最高位，便于逐层遍历。
    pub fn index(self) -> usize {
        ((self.y as usize) << (2 * CHUNK_BITS))
            | ((self.z as usize) << CHUNK_BITS)
            | self.x as usize
    }

    /// 由线性下标还原局部坐标，与 `index` 互逆。
    pub fn from_index(i: usize) -> Self {
        let m = CHUNK_SIZE as usize - 1;
        Self::new(
            (i & m) as u8,
            (i >> (2 * CHUNK_BITS)) as u8,
            ((i >> CHUNK_BITS) & m) as u8,
        )
    }
}
