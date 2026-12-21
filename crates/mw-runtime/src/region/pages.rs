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
                // 页边界不变。每个工作线程先领取连续页，减少只有几十页时的任务窃取。
                let block = (rows.len().div_ceil(size) / (2 * pool.current_num_threads())).max(1);
                rows.par_chunks_mut(size)
                    .with_min_len(block)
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

impl Par<'_> {
    /// 按原下标生成结果，避免先在调用线程填充整张默认表。
    pub fn generate<T: Send, F: Fn(usize) -> T + Send + Sync>(
        self,
        len: usize,
        size: usize,
        f: F,
    ) -> Vec<T> {
        let size = size.max(1);
        if let Some(pool) = self.pool.filter(|_| len > size) {
            pool.install(|| (0..len).into_par_iter().with_min_len(size).map(f).collect())
        } else {
            (0..len).map(f).collect()
        }
    }

    /// 两项无交叉写入的工作共享宿主预算。
    pub fn pair<A: Send, B: Send>(
        self,
        left: impl FnOnce() -> A + Send,
        right: impl FnOnce() -> B + Send,
    ) -> (A, B) {
        match self.pool {
            Some(pool) => pool.install(|| rayon::join(left, right)),
            None => (left(), right()),
        }
    }
}
