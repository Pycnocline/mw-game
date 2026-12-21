//! 世界事件进管网：记下物品管格子，有变化就标记要重建。

use super::*;

impl Pipes {
    /// 世界事件：记下物品管格子，有变化就标记要重建。
    pub fn note(&mut self, world: &World, conduits: &Conduits, events: &[WorldEvent]) {
        let is_pipe = |id: BlockId| {
            conduits
                .blocks()
                .get(id)
                .is_some_and(|(f, _)| f == Family::ItemPipe)
        };
        self.note_specials(world, conduits, events);
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new } => {
                    if !is_pipe(new) {
                        self.forget_filter(pos);
                        self.forget_lists(pos);
                    }
                    self.dirty |= track::track(&mut self.cells, pos, is_pipe(old), is_pipe(new));
                }
                WorldEvent::ChunkLoaded(c) => {
                    transit::scan_chunk(world, c, &mut self.cells, &is_pipe);
                    self.dirty = true;
                }
                _ => {}
            }
        }
    }

    /// 标签变了也要重建。
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }
}
