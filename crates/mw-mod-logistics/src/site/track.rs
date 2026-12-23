//! 管线对世界事件的筛选：无关方块变化不触发整网重建。
use mw_world::{BlockId, BlockPos, ChunkPos, World};
use std::collections::BTreeSet;

/// 扫描一个新载入的区块，把其中的管格记入 `cells`。
pub(super) fn scan_chunk(
    world: &World,
    c: ChunkPos,
    cells: &mut BTreeSet<BlockPos>,
    is_pipe: &dyn Fn(BlockId) -> bool,
) {
    let Some(chunk) = world.chunk(c) else { return };
    if !chunk.palette().iter().copied().any(is_pipe) {
        return;
    }
    let origin = c.origin();
    for (p, id) in chunk.iter() {
        if is_pipe(id) {
            cells.insert(origin.offset([p.x.into(), p.y.into(), p.z.into()]));
        }
    }
}

/// `p` 的六个邻格里有没有已知的管格。
pub(super) fn touches(cells: &BTreeSet<BlockPos>, p: BlockPos) -> bool {
    [
        [1, 0, 0],
        [-1, 0, 0],
        [0, 1, 0],
        [0, -1, 0],
        [0, 0, 1],
        [0, 0, -1],
    ]
    .iter()
    .any(|s| cells.contains(&p.offset(*s)))
}

/// 世界里这一格已经是 `family` 类的管子，但它的方块变化还没交进来。
pub(super) fn unseen(
    cells: &BTreeSet<BlockPos>,
    world: &World,
    conduits: &super::conduits::Conduits,
    family: mw_logistics::conduit::Family,
    p: BlockPos,
) -> bool {
    let block = mw_world::BlockAccess::block(world, p);
    let pipe = block.and_then(|b| conduits.blocks().get(b));
    pipe.is_some_and(|(f, _)| f == family) && !cells.contains(&p)
}

/// 记下一次方块变化对管格集合的影响，返回是否需要重建线路。
/// 无关方块不触发重建；管子旁边的方块可能是端点，换了要重新判断两端。
pub(super) fn track(
    cells: &mut BTreeSet<BlockPos>,
    pos: BlockPos,
    was_pipe: bool,
    is_pipe: bool,
) -> bool {
    if is_pipe {
        cells.insert(pos);
        true
    } else if cells.remove(&pos) || was_pipe {
        true
    } else {
        touches(cells, pos)
    }
}

/// 作废分组在线表里的下标，升序。线表按分组身份升序。
pub(super) fn positions<T>(
    gone: &BTreeSet<BlockPos>,
    runs: &[T],
    head: impl Fn(&T) -> BlockPos,
) -> Vec<usize> {
    gone.iter()
        .filter_map(|h| runs.binary_search_by_key(h, &head).ok())
        .collect()
}

/// 从有序的 `old` 里取出下标在 `dead` 里的项，再把有序的 `fresh` 按身份插进去。
/// 返回新表和取出的项，都保持升序。
pub(super) fn splice<T>(
    old: impl Iterator<Item = T>,
    dead: &[usize],
    fresh: Vec<T>,
    head: impl Fn(&T) -> BlockPos,
) -> (Vec<T>, Vec<T>) {
    let (mut out, mut retired) = (
        Vec::with_capacity(old.size_hint().0 + fresh.len()),
        Vec::new(),
    );
    let mut dead = dead.iter().peekable();
    let mut fresh = fresh.into_iter().peekable();
    for (i, item) in old.enumerate() {
        if dead.next_if_eq(&&i).is_some() {
            retired.push(item);
            continue;
        }
        while let Some(new) = fresh.next_if(|f| head(f) < head(&item)) {
            out.push(new);
        }
        out.push(item);
    }
    out.extend(fresh);
    (out, retired)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pipe_and_adjacent_changes_dirty_the_runs() {
        let mut cells = BTreeSet::new();
        let a = BlockPos::new(0, 0, 0);
        assert!(track(&mut cells, a, false, true), "新管子");
        assert!(
            !track(&mut cells, BlockPos::new(50, 0, 0), false, false),
            "远处无关方块"
        );
        assert!(
            track(&mut cells, BlockPos::new(1, 0, 0), false, false),
            "管子旁边的端点"
        );
        assert!(track(&mut cells, a, true, false), "拆管子");
        assert!(cells.is_empty());
        assert!(
            !track(&mut cells, BlockPos::new(1, 0, 0), false, false),
            "管子拆后旁边不再相关"
        );
    }
}
