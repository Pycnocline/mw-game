//! 流式加载的参数。

#[derive(Clone, Debug)]
pub struct StreamConfig {
    /// 水平加载半径（区块）。
    pub radius_h: i32,
    /// 垂直加载半径（区块）。
    pub radius_v: i32,
    pub threads: usize,
    /// 每次 `update` 最多放入世界的新区块数，按 8 毫秒一帧算，帧更长时按比例增加；另有时间预算。
    pub max_inserts: usize,
    /// 同时在生成中的区块数的基数。帧间隔长、生成快时自动增加，让工作线程够做一帧。
    pub max_generating: usize,
    /// 每次 `update` 最多为光照、网格各复制多少份世界快照，按 8 毫秒一帧算，帧更长时按比例增加；另有时间预算。
    pub max_snapshots: usize,
    /// 远处区块的粗网格环，按 `from` 升序。空表示全部用细网格。
    pub lod: Vec<crate::LodRing>,
    /// 单机干净区块 LRU 缓存的内存预算（字节）；`0` 表示关闭。
    pub clean_cache_bytes: usize,
}

pub(crate) fn clamp_default_threads(cores: usize) -> usize {
    cores.saturating_sub(1).clamp(1, 64)
}

impl Default for StreamConfig {
    fn default() -> Self {
        let threads = std::thread::available_parallelism()
            .map_or(2, |n| clamp_default_threads(n.get()))
            .clamp(1, 64);
        StreamConfig {
            radius_h: 8,
            radius_v: 6,
            threads,
            max_inserts: 72,
            max_generating: threads * 4,
            max_snapshots: 24,
            lod: Vec::new(),
            clean_cache_bytes: crate::default_clean_cache_bytes(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_threads_are_clamped_to_safe_bounds() {
        assert_eq!(clamp_default_threads(0), 1);
        assert_eq!(clamp_default_threads(1), 1);
        assert_eq!(clamp_default_threads(2), 1);
        assert_eq!(clamp_default_threads(5), 4);
        assert_eq!(clamp_default_threads(17), 16);
        assert_eq!(clamp_default_threads(128), 64);
        assert_eq!(clamp_default_threads(usize::MAX), 64);
        let cfg = StreamConfig::default();
        assert!((1..=64).contains(&cfg.threads));
        assert_eq!(cfg.max_generating, cfg.threads * 4);
    }
}
