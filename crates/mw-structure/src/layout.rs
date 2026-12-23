//! 大蓝图的查找表：世界坐标是第几格，一个区块里有哪几格。

use crate::blueprint::{Blueprint, Facing};
use crate::check::at;
use crate::incremental::LARGE;
use mw_world::{delta3, BlockId, BlockPos, ChunkPos, CHUNK_SIZE};
use std::collections::HashMap;

/// 把朝向转过的偏移转回朝北。
fn unrotate(facing: Facing, v: [i32; 3]) -> [i32; 3] {
    match facing {
        Facing::North => Facing::North,
        Facing::East => Facing::West,
        Facing::South => Facing::South,
        Facing::West => Facing::East,
    }
    .rotate(v)
}

/// 一份大蓝图的查找表，所有同蓝图的结构共用。下标是格子在蓝图里的次序。
pub(crate) struct Layout {
    pub(crate) offsets: Vec<[i32; 3]>,
    by_offset: HashMap<[i32; 3], u32>,
    /// 同一偏移列了不止一次时，后面几次的下标。
    again: HashMap<[i32; 3], Vec<u32>>,
    /// 按 16 格见方分桶的下标。
    buckets: HashMap<[i32; 3], Vec<u32>>,
}

impl Layout {
    /// 够大、不伸缩的蓝图才建表。控制器那格或同一格列两次都照样能建。
    pub(crate) fn of(bp: &Blueprint, large: Option<usize>) -> Option<Layout> {
        if bp.telescope.is_some() || bp.cells.len() < large.unwrap_or(LARGE) {
            return None;
        }
        let mut layout = Layout {
            offsets: bp.cells.iter().map(|c| c.at).collect(),
            by_offset: HashMap::with_capacity(bp.cells.len()),
            again: HashMap::new(),
            buckets: HashMap::new(),
        };
        for (i, &o) in layout.offsets.iter().enumerate() {
            if *layout.by_offset.entry(o).or_insert(i as u32) != i as u32 {
                layout.again.entry(o).or_default().push(i as u32);
            }
            let key = o.map(|v| v.div_euclid(CHUNK_SIZE));
            layout.buckets.entry(key).or_default().push(i as u32);
        }
        Some(layout)
    }

    /// 世界坐标 `pos` 是朝 `facing` 时的哪几格。
    pub(crate) fn indices(
        &self,
        origin: BlockPos,
        facing: Facing,
        pos: BlockPos,
    ) -> impl Iterator<Item = usize> + '_ {
        let d = delta3([pos.x, pos.y, pos.z], [origin.x, origin.y, origin.z]);
        let o = unrotate(facing, d);
        let first = self.by_offset.get(&o);
        let more = self.again.get(&o).into_iter().flatten();
        first.into_iter().chain(more).map(|&i| i as usize)
    }

    /// 落在 `chunk` 里的格子下标。
    pub(crate) fn within(
        &self,
        origin: BlockPos,
        facing: Facing,
        chunk: ChunkPos,
    ) -> impl Iterator<Item = usize> + '_ {
        let low = chunk.origin();
        let a = delta3([low.x, low.y, low.z], [origin.x, origin.y, origin.z]);
        let b = a.map(|v| v.saturating_add(CHUNK_SIZE - 1));
        let (a, b) = (unrotate(facing, a), unrotate(facing, b));
        let lo: [i32; 3] = std::array::from_fn(|i| a[i].min(b[i]));
        let hi: [i32; 3] = std::array::from_fn(|i| a[i].max(b[i]));
        let key = |v: i32| v.div_euclid(CHUNK_SIZE);
        let inside = move |&&i: &&u32| {
            let o = self.offsets[i as usize];
            (0..3).all(|k| (lo[k]..=hi[k]).contains(&o[k]))
        };
        (key(lo[0])..=key(hi[0]))
            .flat_map(move |x| (key(lo[1])..=key(hi[1])).map(move |y| (x, y)))
            .flat_map(move |(x, y)| (key(lo[2])..=key(hi[2])).map(move |z| [x, y, z]))
            .filter_map(|k| self.buckets.get(&k))
            .flatten()
            .filter(inside)
            .map(|&i| i as usize)
    }

    /// 成形结构在 `chunk` 里最后见到的方块。`seen` 的第一项是控制器。
    pub(crate) fn seen_in<'a>(
        &'a self,
        origin: BlockPos,
        facing: Facing,
        chunk: ChunkPos,
        seen: &'a [BlockId],
    ) -> impl Iterator<Item = (BlockPos, BlockId)> + 'a {
        let cells = self.within(origin, facing, chunk).filter_map(move |i| {
            let pos = at(origin, facing, self.offsets[i]);
            seen.get(i + 1).map(|&b| (pos, b))
        });
        let own = (origin.chunk() == chunk)
            .then(|| seen.first().map(|&b| (origin, b)))
            .flatten();
        own.into_iter().chain(cells)
    }
}
