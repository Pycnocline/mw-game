//! 一次改写同一区块里的许多格：挖掘和爆炸这类成片改动的写入口。
//!
//! 结果与逐格调用 [`World::set_block_with`] 相同（方块、事件次序、待重建的网格与光照、修改记录），
//! 只是区块只查一次，各种标记也只在最后落一次。

use std::sync::Arc;

use crate::block::{BlockId, BlockRegistry, AIR};
use crate::coords::{ChunkPos, LocalPos};
use crate::world::{World, WorldEvent};

/// 落在区块边缘的格子会被哪些方向的相邻区块采样到，27 个方向各占一位。
#[derive(Default)]
struct Reach(u32);

impl Reach {
    /// 低边、内部、高边：各轴上这一格够得到的方向，三位依次对应 -1、0、+1。
    fn axis(v: u8) -> u32 {
        match v {
            0 => 0b011,
            15 => 0b110,
            _ => 0b010,
        }
    }

    fn add(&mut self, p: LocalPos) {
        let (x, y, z) = (Self::axis(p.x), Self::axis(p.y), Self::axis(p.z));
        for dy in (0..3).filter(|d| (y >> d) & 1 == 1) {
            for dz in (0..3).filter(|d| (z >> d) & 1 == 1) {
                self.0 |= x << (dy * 9 + dz * 3);
            }
        }
    }

    fn chunks(&self, c: ChunkPos) -> impl Iterator<Item = ChunkPos> + '_ {
        (0i32..27)
            .filter(|i| (self.0 >> i) & 1 == 1)
            .map(move |i| ChunkPos::new(c.x + i % 3 - 1, c.y + i / 9 - 1, c.z + i / 3 % 3 - 1))
    }
}

impl World {
    /// 把 `chunk` 里的各格依次改成给定方块，返回实际改变的格数。区块未加载时什么都不做。
    /// 有外部状态、宿主不许替换的格子跳过，见 [`World::set_edit_check`]。
    pub fn edit_chunk(
        &mut self,
        chunk: ChunkPos,
        edits: &[(LocalPos, BlockId)],
        registry: &dyn BlockRegistry,
    ) -> usize {
        let Some(slot) = self.chunks.get_mut(&chunk) else {
            return 0;
        };
        let origin = chunk.origin();
        let at = |p: LocalPos| origin.offset([i32::from(p.x), i32::from(p.y), i32::from(p.z)]);
        let check = self.edit_check.as_ref();
        let refused = |p, old| old != AIR && check.is_some_and(|check| !check(at(p)));
        // 写时复制只在确有改动时发生。
        let idle = |&(p, id): &(LocalPos, BlockId)| {
            let old = slot.get(p);
            old == id || refused(p, old)
        };
        if edits.iter().all(idle) {
            return 0;
        }
        let data = Arc::make_mut(slot);
        // 只有存着断面的区块才需要记下改了哪些格。
        let mut uncut = self.cuts.contains_key(&chunk).then(Vec::new);
        let (mut reach, mut changed) = (Reach::default(), 0);
        // 连续相同的一对新旧方块只比较一次光学属性。
        let (mut relight, mut last) = (false, None);
        let light = |b| {
            (
                registry.is_opaque(b),
                registry.emission(b),
                registry.light_filter(b),
            )
        };
        for &(p, id) in edits {
            let old = data.get(p);
            if old == id || refused(p, old) {
                continue;
            }
            data.set(p, id);
            self.events.push(WorldEvent::BlockChanged {
                pos: at(p),
                old,
                new: id,
            });
            if !relight && last != Some((old, id)) {
                relight = light(old) != light(id);
                last = Some((old, id));
            }
            reach.add(p);
            uncut.iter_mut().for_each(|list| list.push(at(p)));
            changed += 1;
        }
        if changed == 0 {
            return 0;
        }
        for pos in uncut.into_iter().flatten() {
            self.set_cut(pos, 0);
        }
        for n in reach.chunks(chunk) {
            if self.chunks.contains_key(&n) {
                self.dirty.insert(n);
            }
        }
        if relight {
            self.light_dirty.insert(chunk);
            self.bump_light_revision(chunk);
        }
        self.modified.insert(chunk);
        changed
    }
}
