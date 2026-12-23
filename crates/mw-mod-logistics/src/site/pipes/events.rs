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
                    let hit = track::track(&mut self.cells, pos, is_pipe(old), is_pipe(new));
                    self.touch(hit, pos);
                }
                WorldEvent::ChunkLoaded(c) => {
                    track::scan_chunk(world, c, &mut self.cells, &is_pipe);
                    self.touch_chunk(c);
                    self.dirty = true;
                }
                // 区块卸载保留上一次载全的管线继续运货，等重新载入或已载入部分变动时再复核。
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
    }

    /// 要重建，并且重扫全部管网。
    pub fn mark_dirty(&mut self) {
        self.mark(&Scope::everything());
    }

    /// 标签或箭头在这个范围里变了，要重建。
    pub fn mark(&mut self, scope: &Scope) {
        self.dirty = true;
        self.scope.merge(scope);
    }

    /// 下次重建时重扫全部，但不因此触发重建。给增量重扫当对照。
    #[cfg(test)]
    pub(in crate::site) fn rescan_all(&mut self) {
        self.scope = Scope::everything();
    }

    /// `changed` 时标记要重建，并重扫这一格周围的管网。
    pub(super) fn touch(&mut self, changed: bool, cell: BlockPos) {
        if changed {
            self.dirty = true;
            self.scope.add(cell);
        }
    }
}
