//! 在同一模拟池里执行有屏障的任务，避免每个阶段从主线程重新提交。
use super::{Par, SimPool};
use rayon::prelude::*;

impl SimPool {
    /// 在本池内完成一项带子阶段的任务。返回时所有借用已归还。
    pub fn install<T: Send>(&self, f: impl FnOnce() -> T + Send) -> T {
        self.0.install(f)
    }
}

impl Par<'_> {
    /// 每次借出一个互不重叠的页和首行下标。页内次序固定，页间无先后约束。
    pub fn pages<T: Send>(
        self,
        rows: &mut [T],
        size: usize,
        f: impl Fn(usize, &mut [T]) + Sync + Send,
    ) {
        let size = size.max(1);
        if let Some(pool) = self.pool.filter(|_| rows.len() > size) {
            pool.install(|| {
                rows.par_chunks_mut(size)
                    .enumerate()
                    .for_each(|(i, page)| f(i * size, page))
            });
        } else {
            for (i, page) in rows.chunks_mut(size).enumerate() {
                f(i * size, page);
            }
        }
    }
}
