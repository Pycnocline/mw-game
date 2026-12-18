//! 世界坐标。x、z 为水平轴，y 向上。区块为 16 × 16 × 16 的立方体，向上下无限延伸。

/// 区块边长的二进制位数。
pub const CHUNK_BITS: u32 = 4;
/// 区块边长。
pub const CHUNK_SIZE: i32 = 1 << CHUNK_BITS;
/// 区块内方块数。
pub const CHUNK_VOLUME: usize = (CHUNK_SIZE * CHUNK_SIZE * CHUNK_SIZE) as usize;

/// 六个面。顺序固定，可作数组下标。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    PosX,
    NegX,
    PosY,
    NegY,
    PosZ,
    NegZ,
}

impl Face {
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
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl BlockPos {
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    pub fn offset(self, d: [i32; 3]) -> Self {
        Self::new(self.x + d[0], self.y + d[1], self.z + d[2])
    }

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
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl ChunkPos {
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
    pub x: u8,
    pub y: u8,
    pub z: u8,
}

impl LocalPos {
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

    pub fn from_index(i: usize) -> Self {
        let m = CHUNK_SIZE as usize - 1;
        Self::new(
            (i & m) as u8,
            (i >> (2 * CHUNK_BITS)) as u8,
            ((i >> CHUNK_BITS) & m) as u8,
        )
    }
}
