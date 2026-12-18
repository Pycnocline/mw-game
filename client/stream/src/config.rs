//! 流式加载的参数。

#[derive(Clone, Debug)]
pub struct StreamConfig {
    /// 水平加载半径（区块）。
    pub radius_h: i32,
    /// 垂直加载半径（区块）。
    pub radius_v: i32,
    pub threads: usize,
    /// 每次 `update` 最多放入世界的新区块数，限制主线程耗时。
    pub max_inserts: usize,
    /// 同时在生成中的区块数。越小，玩家转向时多余的工作越少。
    pub max_generating: usize,
    /// 每次 `update` 最多为光照、网格各复制多少份世界快照，限制主线程耗时。
    pub max_snapshots: usize,
    /// 远处区块的粗网格环，按 `from` 升序。空表示全部用细网格。
    pub lod: Vec<crate::LodRing>,
}

impl Default for StreamConfig {
    fn default() -> Self {
        let threads =
            std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(1).max(1));
        StreamConfig {
            radius_h: 8,
            radius_v: 6,
            threads,
            max_inserts: 24,
            max_generating: threads * 4,
            max_snapshots: 24,
            lod: Vec::new(),
        }
    }
}
