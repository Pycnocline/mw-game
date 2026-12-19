//! 体素渲染每帧统计信息与纯计算辅助函数。

/// 体素渲染器上一帧的统计快照（逐帧绘制统计读取的是上一帧结果），供 F3 调试面板与基准测试读取。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VoxelStats {
    /// 本帧视锥剔除后的可见区块数（截断前）。
    pub visible_chunks: usize,
    /// 本帧实际进入绘制队列的区块数。
    pub drawn_chunks: usize,
    /// 本帧因绘制上限被截断丢弃的区块数。
    pub truncated_chunks: usize,
    /// 本帧主通道预计提交的 Draw Call 数（含不透明、动态附加与半透明）。
    pub draw_calls: usize,
    /// `Arena` 当前已分配的缓冲页数。
    pub arena_pages: usize,
    /// `Arena` 当前已占用的顶点数。
    pub arena_vertices: u32,
    /// `Arena` 当前已占用的索引数。
    pub arena_indices: u32,
    /// 累计触发阴影图重绘的次数（供真机评估阴影缓存重绘率）。
    pub shadow_redraws: u64,
}

impl VoxelStats {
    /// 根据可见数、绘制数、Draw Call 数与 `Arena` 占用构造统计快照。
    pub fn from_counts(
        visible_chunks: usize,
        drawn_chunks: usize,
        draw_calls: usize,
        arena_pages: usize,
        arena_vertices: u32,
        arena_indices: u32,
    ) -> Self {
        Self {
            visible_chunks,
            drawn_chunks,
            truncated_chunks: visible_chunks.saturating_sub(drawn_chunks),
            draw_calls,
            arena_pages,
            arena_vertices,
            arena_indices,
            shadow_redraws: 0,
        }
    }

    /// 记录累计阴影图重绘次数。
    pub fn with_shadow_redraws(mut self, shadow_redraws: u64) -> Self {
        self.shadow_redraws = shadow_redraws;
        self
    }

    /// 刷新 `Arena` 相关实时字段（页数、顶点数、索引数）。
    pub fn with_arena(mut self, pages: usize, vertices: u32, indices: u32) -> Self {
        self.arena_pages = pages;
        self.arena_vertices = vertices;
        self.arena_indices = indices;
        self
    }
}

/// 统计按单区块提交路径下主通道（不透明 + 附加动态模型 + 半透明）的 Draw Call 数。
#[cfg(test)]
pub(super) fn count_chunk_draw_calls(parts: impl IntoIterator<Item = (bool, bool, bool)>) -> usize {
    parts
        .into_iter()
        .map(|(opaque, extra, translucent)| {
            usize::from(opaque) + usize::from(extra) + usize::from(translucent)
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_tracks_truncation_draw_calls_and_pages() {
        let visible = 5000;
        let drawn = super::super::INITIAL_DRAWN_CAP.min(visible);
        let draw_calls =
            count_chunk_draw_calls((0..drawn).map(|i| (true, i % 10 == 0, i % 4 == 0)));
        let stats = VoxelStats::from_counts(visible, drawn, draw_calls, 3, 120_000, 180_000);
        assert_eq!(stats.visible_chunks, 5000);
        assert_eq!(stats.drawn_chunks, 4096);
        assert_eq!(stats.truncated_chunks, 904);
        assert_eq!(stats.draw_calls, 4096 + 410 + 1024);
        assert_eq!(stats.arena_pages, 3);
        assert_eq!(stats.arena_vertices, 120_000);
        assert_eq!(stats.arena_indices, 180_000);
    }

    #[test]
    fn stats_without_truncation_has_zero_dropped() {
        let stats = VoxelStats::from_counts(1000, 1000, 1250, 1, 50_000, 75_000);
        assert_eq!(stats.truncated_chunks, 0);
        let refreshed = stats.with_arena(2, 60_000, 90_000);
        assert_eq!(refreshed.arena_pages, 2);
        assert_eq!(refreshed.arena_vertices, 60_000);
        assert_eq!(refreshed.arena_indices, 90_000);
        assert_eq!(refreshed.draw_calls, 1250);
    }

    #[test]
    fn saturates_if_drawn_exceeds_visible() {
        let stats = VoxelStats::from_counts(10, 12, 12, 1, 0, 0);
        assert_eq!(stats.truncated_chunks, 0);
    }
}
