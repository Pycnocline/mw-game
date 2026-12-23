//! 按 16×16×16 区块分桶。停放只影响热区遍历，远处生产仍可读写和结算整份账目。

use mw_coord::Coord;
use std::collections::BTreeMap;

/// 方块的世界坐标，按 x、y、z 排序。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlockPos {
    /// 水平坐标。
    pub x: Coord,
    /// 高度。
    pub y: Coord,
    /// 纵深。
    pub z: Coord,
}

/// 区块坐标，每一轴以区块为单位。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChunkPos {
    /// 水平坐标。
    pub x: Coord,
    /// 高度。
    pub y: Coord,
    /// 纵深。
    pub z: Coord,
}

impl BlockPos {
    /// 用世界方块坐标构造位置。
    pub const fn new(x: Coord, y: Coord, z: Coord) -> Self {
        Self { x, y, z }
    }

    /// 依次为 x、y、z 的数组，供存档读写。
    pub const fn to_array(self) -> [Coord; 3] {
        [self.x, self.y, self.z]
    }

    /// 由 [`BlockPos::to_array`] 的数组还原。
    pub const fn from_array([x, y, z]: [Coord; 3]) -> Self {
        Self { x, y, z }
    }

    /// 负坐标按向下取整划分区块。
    pub const fn chunk(self) -> ChunkPos {
        ChunkPos {
            x: self.x.div_euclid(16),
            y: self.y.div_euclid(16),
            z: self.z.div_euclid(16),
        }
    }
}

#[derive(Clone, Debug)]
struct Bucket<C> {
    parked: bool,
    entries: Vec<(BlockPos, C)>,
}

impl<C> Bucket<C> {
    fn locate(&self, pos: BlockPos) -> Result<usize, usize> {
        self.entries.binary_search_by_key(&pos, |&(p, _)| p)
    }
}

/// 一个组件类型的方块存储。桶内按位置排序，常规查找和更新也适用于停放区块。
/// 区块卸载时由模块显式停放局部组件，持久生产可保留运行或按游戏时间延迟结算。
#[derive(Clone, Debug)]
pub struct BlockStore<C> {
    chunks: BTreeMap<ChunkPos, Bucket<C>>,
}

impl<C> Default for BlockStore<C> {
    fn default() -> Self {
        Self {
            chunks: BTreeMap::new(),
        }
    }
}

impl<C> BlockStore<C> {
    /// 设置该格的组件，返回被替换的旧值。向已停放的桶内写入不会唤醒它。
    pub fn insert(&mut self, pos: BlockPos, component: C) -> Option<C> {
        let bucket = self.chunks.entry(pos.chunk()).or_insert_with(|| Bucket {
            parked: false,
            entries: Vec::new(),
        });
        match bucket.locate(pos) {
            Ok(i) => Some(std::mem::replace(&mut bucket.entries[i].1, component)),
            Err(i) => {
                bucket.entries.insert(i, (pos, component));
                None
            }
        }
    }

    /// 读取指定位置的组件。
    pub fn get(&self, pos: BlockPos) -> Option<&C> {
        let bucket = self.chunks.get(&pos.chunk())?;
        let i = bucket.locate(pos).ok()?;
        Some(&bucket.entries[i].1)
    }

    /// 更新指定位置的组件。
    pub fn get_mut(&mut self, pos: BlockPos) -> Option<&mut C> {
        let bucket = self.chunks.get_mut(&pos.chunk())?;
        let i = bucket.locate(pos).ok()?;
        Some(&mut bucket.entries[i].1)
    }

    /// 拆除该格的组件，同时释放空桶。
    pub fn remove(&mut self, pos: BlockPos) -> Option<C> {
        let bucket = self.chunks.get_mut(&pos.chunk())?;
        let i = bucket.locate(pos).ok()?;
        let (_, value) = bucket.entries.remove(i);
        if bucket.entries.is_empty() {
            self.chunks.remove(&pos.chunk());
        }
        Some(value)
    }

    /// 整桶移出热区遍历，不复制或删除组件。返回状态是否改变。
    pub fn park(&mut self, chunk: ChunkPos) -> bool {
        self.chunks
            .get_mut(&chunk)
            .is_some_and(|b| !std::mem::replace(&mut b.parked, true))
    }

    /// 整桶恢复热区遍历，返回状态是否改变。
    pub fn resume(&mut self, chunk: ChunkPos) -> bool {
        self.chunks
            .get_mut(&chunk)
            .is_some_and(|b| std::mem::replace(&mut b.parked, false))
    }

    /// 仅遍历未停放的组件，供需要热区状态的系统使用。
    pub fn active(&self) -> impl Iterator<Item = (BlockPos, &C)> {
        self.chunks
            .values()
            .filter(|b| !b.parked)
            .flat_map(|b| b.entries.iter().map(|(pos, value)| (*pos, value)))
    }

    /// 按区块及桶内位置升序读取全部状态和停放标记，供存档与摘要使用。
    pub fn buckets(&self) -> impl Iterator<Item = (ChunkPos, bool, &[(BlockPos, C)])> {
        self.chunks
            .iter()
            .map(|(chunk, b)| (*chunk, b.parked, b.entries.as_slice()))
    }
}
