//! 换渲染原点：渲染器里按旧原点记下的位置一起挪过去。见 [`crate::origin`]。
use super::VoxelRenderer;
use crate::origin::Origin;

impl VoxelRenderer {
    /// 当前的渲染原点。自己按世界坐标算相位的画法（云）据此接续。
    pub fn origin(&self) -> Origin {
        self.origin
    }

    pub(crate) fn rebase(&mut self, next: Origin) {
        if next == self.origin {
            return;
        }
        let by = next.since(self.origin);
        let chunks = next.since_chunks(self.origin);
        self.origin = next;
        for dropped in self.chunks.shift(chunks) {
            super::chunk_store::release([&mut self.arena, &mut self.translucent_arena], &dropped);
        }
        self.water.levels.shift(chunks);
        for space in self.spaces.all.values_mut() {
            space.shift(by);
        }
        for layer in &mut self.casters {
            layer.cache.reset();
        }
        if let Some(maps) = self.shadow.as_mut().and_then(|s| s.lamps.as_mut()) {
            maps.forget();
        }
        // 上一帧的部件姿态按旧原点算，这一帧当作没有。
        self.parts.forget();
    }
}
