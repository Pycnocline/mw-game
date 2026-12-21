//! 在同一模拟池里执行有屏障的任务，避免每个阶段从主线程重新提交。
use super::{Par, SimPool};
use rayon::prelude::*;
use std::sync::Mutex;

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
    /// 连续页按工作线程编号均分。同一个池、相同页数的各轮始终由同一线程处理同一组页。
    /// 页数少于线程数时退回普通分页。分区只决定归属，不改变页边界、回调下标和提交顺序。
    /// 这是全池屏障，调用方和回调不能等待池内其他任务持有的资源。
    pub fn fixed_pages<T: Send>(
        self,
        rows: &mut [T],
        size: usize,
        f: impl Fn(usize, &mut [T]) + Sync + Send,
    ) {
        let size = size.max(1);
        let pages = rows.len().div_ceil(size);
        let Some(pool) = self.pool else {
            return self.pages(rows, size, f);
        };
        let workers = pool.current_num_threads();
        if workers == 1 || pages < workers {
            return self.pages(rows, size, f);
        }
        let mut slots = Vec::with_capacity(workers);
        let mut rest = rows;
        let mut first = 0;
        for worker in 0..workers {
            let count = pages / workers + usize::from(worker < pages % workers);
            let len = count.saturating_mul(size).min(rest.len());
            let (part, tail) = rest.split_at_mut(len);
            // 每个槽只有对应工作线程取一次。交接的是互斥的可写切片，T 无需 Sync。
            slots.push(Mutex::new(Some((first, part))));
            first += len;
            rest = tail;
        }
        let run = |worker: usize| {
            let (first, part) = slots[worker].lock().unwrap().take().unwrap();
            // 槽锁已释放。整组页顺序执行，组内不再拆分或窃取。
            for (i, page) in part.chunks_mut(size).enumerate() {
                f(first + i * size, page);
            }
        };
        if pool.current_thread_index().is_some() {
            pool.broadcast(|w| run(w.index()));
        } else {
            // 短任务在调用者真正挂起前通常已经结束。等待有界，慢任务仍然由作用域负责唤醒。
            let remaining = std::sync::atomic::AtomicUsize::new(workers);
            pool.in_place_scope(|scope| {
                scope.spawn_broadcast(|_, w| {
                    run(w.index());
                    remaining.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
                });
                for _ in 0..2048 {
                    if remaining.load(std::sync::atomic::Ordering::Relaxed) == 0 {
                        break;
                    }
                    std::hint::spin_loop();
                }
            });
        }
    }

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

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn contiguous_owners_stay_on_the_same_workers_across_frames() {
        for workers in [2, 3, 4, 8] {
            let pool = SimPool::new(workers).unwrap();
            // 页宽 3，40 个整页和一个尾页，覆盖非整除分区。
            let mut rows: Vec<_> = (0..122).map(|_| Cell::new((0, 0, 0))).collect();
            for frame in 0..8 {
                let mut visit = || {
                    pool.par().fixed_pages(&mut rows, 3, |first, page| {
                        let worker = pool.0.current_thread_index().unwrap();
                        for row in page {
                            let (seen, old_first, old_worker) = row.get();
                            assert_eq!(seen, frame);
                            if frame != 0 {
                                assert_eq!((old_first, old_worker), (first, worker));
                            }
                            row.set((seen + 1, first, worker));
                        }
                    });
                };
                if frame % 2 == 0 {
                    pool.install(visit);
                } else {
                    visit();
                }
            }
            for (i, row) in rows.iter().enumerate() {
                let (seen, first, worker) = row.get();
                assert_eq!((seen, first), (8, i / 3 * 3));
                let start = worker * (41 / workers) + worker.min(41 % workers);
                let count = 41 / workers + usize::from(worker < 41 % workers);
                assert!((start..start + count).contains(&(i / 3)));
            }
        }
    }

    #[test]
    fn nested_networks_and_join_share_one_pool() {
        let pool = SimPool::new(4).unwrap();
        let par = pool.par();
        let mut networks = [[0; 18]; 9];
        par.fixed_pages(&mut networks, 1, |id, net| {
            let (left, right) = net[0].split_at_mut(9);
            let update = |rows: &mut [usize]| {
                par.fixed_pages(rows, 2, |first, page| {
                    assert!(pool.0.current_thread_index().is_some());
                    page.iter_mut()
                        .for_each(|row| *row += 10 * (id + 1) + first);
                })
            };
            par.pair(|| update(left), || update(right));
        });
        for (id, net) in networks.iter().enumerate() {
            for (i, &row) in net.iter().enumerate() {
                assert_eq!(row, 10 * (id + 1) + i % 9 / 2 * 2);
            }
        }
    }

    #[test]
    fn small_and_serial_inputs_keep_exact_page_offsets() {
        let pool = SimPool::new(4).unwrap();
        for par in [Par::serial(), pool.par()] {
            for size in [0, 1, 2, 3, 4, 9, usize::MAX] {
                let mut cells = [usize::MAX; 7];
                par.fixed_pages(&mut cells, size, |first, page| page.fill(first));
                for (i, first) in cells.into_iter().enumerate() {
                    assert_eq!(first, i - i % size.max(1));
                }
            }
            par.fixed_pages(&mut [] as &mut [u8], 5, |_, _| unreachable!());
        }
    }
}
