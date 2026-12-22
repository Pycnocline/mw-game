//! 跟踪器里与“区块不在场”有关的部分：流出时记住成形结构的样子，读档时把样子接回来。

use crate::check::{footprint, Check, Formed};
use crate::memory::Remembered;
use crate::tracker::Structures;
use crate::{Blueprint, Facing};
use mw_world::{BlockAccess, BlockId, BlockPos, ChunkPos, World, AIR};

/// 一座成形结构的形状。方块不在里面：读档时从同一代地形读，不存第二份。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub controller: BlockPos,
    pub facing: Facing,
    pub segments: u32,
}

fn fits(bp: &Blueprint, segments: u32) -> bool {
    match &bp.telescope {
        Some(t) => (t.min..=t.max).contains(&segments),
        None => segments == 0,
    }
}

impl Structures {
    /// 补上记忆的世界，见 [`Remembered`]。
    pub fn view<'a>(&'a self, world: &'a dyn BlockAccess) -> Remembered<'a> {
        Remembered {
            world,
            memory: &self.memory,
        }
    }

    /// A chunk went away. Formed structures keep the blocks they had in it, so they
    /// stay formed until something that is loaded contradicts them. If the chunk is
    /// back already this does nothing.
    pub fn on_chunk_unloaded(&mut self, world: &dyn BlockAccess, chunk: ChunkPos) {
        if world.block(chunk.origin()).is_some() {
            return;
        }
        for c in self.index.touching(chunk) {
            let Some(t) = self.tracked.get(&c) else {
                continue;
            };
            let Check::Formed(f) = &t.last else {
                continue;
            };
            if let Some(layout) = &self.layouts[t.blueprint] {
                for (pos, block) in layout.seen_in(c, f.facing, chunk, &t.seen) {
                    self.memory.keep(pos, block);
                }
                continue;
            }
            let cells = footprint(&self.blueprints[t.blueprint], c, f.facing, f.segments);
            for (pos, &block) in cells.zip(&t.seen).filter(|(p, _)| p.chunk() == chunk) {
                self.memory.keep(pos, block);
            }
        }
        self.defer_chunk(chunk);
    }

    /// A chunk changed or came in without a recheck being due yet. Results stay
    /// until [`Self::on_chunks_loaded`] runs or a block changes within
    /// [`Blueprint::reach`] of the controller; either then rechecks what reaches it.
    pub fn defer_chunk(&mut self, chunk: ChunkPos) {
        if self.index.touches(chunk) {
            self.note_chunk(chunk);
            self.deferred.insert(chunk);
        }
    }

    /// 这个区块不在场，而且有成形结构的格子记在里面。它一回来就要用 [`Self::on_chunks_loaded`] 核对。
    pub fn remembers(&self, chunk: ChunkPos) -> bool {
        self.memory.holds(chunk)
    }

    /// 全部成形结构的形状，按控制器位置排序，供存档。
    pub fn shapes(&self) -> impl Iterator<Item = Shape> + '_ {
        self.tracked.iter().filter_map(|(&controller, t)| {
            let Check::Formed(f) = &t.last else {
                return None;
            };
            Some(Shape {
                controller,
                facing: f.facing,
                segments: f.segments,
            })
        })
    }

    /// 读档：区块都还没载入时，按存下的形状接回成形结构。`read` 从存下的地形批量取方块。
    /// 返回接回来的控制器与它的方块；对不上蓝图的不接，等区块载入后照常检查。
    ///
    /// 宿主只存改过的区块，读不到的格子落在从没改过的地形里，不会有放下的部件，按空处理：
    /// 只有可空的格子能这样通过，必需的部件读不到就接不回。
    pub fn recall<E>(
        &mut self,
        shapes: &[Shape],
        mut read: impl FnMut(&[BlockPos]) -> Result<Vec<Option<BlockId>>, E>,
    ) -> Result<Vec<(BlockPos, BlockId)>, E> {
        let at: Vec<BlockPos> = shapes.iter().map(|s| s.controller).collect();
        let mut known = Vec::new();
        let mut cells = Vec::new();
        for (shape, block) in shapes.iter().zip(read(&at)?) {
            let Some((block, blueprint)) = block.and_then(|b| Some((b, self.blueprint_for(b)?)))
            else {
                continue;
            };
            let bp = &self.blueprints[blueprint];
            if fits(bp, shape.segments) && !self.tracked.contains_key(&shape.controller) {
                known.push((shape, block, blueprint));
                cells.extend(footprint(
                    bp,
                    shape.controller,
                    shape.facing,
                    shape.segments,
                ));
            }
        }
        for (&pos, block) in cells.iter().zip(read(&cells)?) {
            self.memory.keep(pos, block.unwrap_or(AIR));
        }
        let nothing = World::new();
        let mut out = Vec::new();
        for (shape, block, blueprint) in known {
            // 上次就是成形的，长度已经确定；检查会补全格子与口。
            let last = Check::Formed(Formed {
                facing: shape.facing,
                segments: shape.segments,
                cells: Vec::new(),
                ports: Vec::new(),
            });
            self.track(shape.controller, blueprint, last);
            self.recheck(&nothing, shape.controller, &mut Vec::new());
            if matches!(self.state(shape.controller), Some(Check::Formed(_))) {
                out.push((shape.controller, block));
            }
        }
        Ok(out)
    }
}
