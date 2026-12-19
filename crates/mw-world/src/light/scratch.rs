//! 光照泛洪的线程局部工作缓冲，避免每次 `compute_region` 重复堆分配。

use std::cell::RefCell;
use std::collections::VecDeque;

use super::N3;

/// `compute_region` 复用的一组临时数组与 BFS 队列。
pub(super) struct LightScratch {
    pub(super) opaque: Vec<bool>,
    pub(super) emit: Vec<u8>,
    pub(super) filter: Vec<u8>,
    pub(super) sky: Vec<u8>,
    pub(super) block: Vec<u8>,
    pub(super) queue: VecDeque<usize>,
}

impl Default for LightScratch {
    fn default() -> Self {
        Self {
            opaque: vec![true; N3],
            emit: vec![0; N3],
            filter: vec![0; N3],
            sky: vec![0; N3],
            block: vec![0; N3],
            queue: VecDeque::new(),
        }
    }
}

impl LightScratch {
    fn reset(&mut self) {
        self.opaque.fill(true);
        self.emit.fill(0);
        self.filter.fill(0);
        self.sky.fill(0);
        self.block.fill(0);
        self.queue.clear();
    }
}

thread_local! {
    static SCRATCH: RefCell<LightScratch> = RefCell::new(LightScratch::default());
}

/// 在当前线程的复用缓冲上执行光照计算闭包。
pub(super) fn with_scratch<R>(f: impl FnOnce(&mut LightScratch) -> R) -> R {
    SCRATCH.with(|cell| {
        let mut s = cell.borrow_mut();
        s.reset();
        f(&mut s)
    })
}
