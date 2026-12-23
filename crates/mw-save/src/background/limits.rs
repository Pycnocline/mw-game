//! 写盘背压的阈值。

/// 背压阈值，先到为准。
#[derive(Clone, Copy, Debug)]
pub struct SaveLimits {
    /// 软上限：待提交区块数达到它就提前交给写盘线程。
    pub soft_chunks: usize,
    /// 软上限：待提交字节数达到它就提前交给写盘线程。
    pub soft_bytes: usize,
    /// 硬上限：待提交区块数达到它，主线程要等落盘。
    pub hard_chunks: usize,
    /// 硬上限：待提交字节数达到它，主线程要等落盘。
    pub hard_bytes: usize,
}

impl Default for SaveLimits {
    fn default() -> Self {
        Self {
            soft_chunks: 8192,
            soft_bytes: 64 << 20,
            hard_chunks: 16384,
            hard_bytes: 128 << 20,
        }
    }
}
