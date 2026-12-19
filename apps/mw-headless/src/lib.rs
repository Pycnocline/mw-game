//! 无窗口运行器与基准共用的电路接线与宿主分页执行器。
#![deny(missing_docs)]
#![forbid(unsafe_code)]

use rayon::prelude::*;

/// 必须在宿主线程池的 `install` 回调内使用。所有页共用当前线程预算。
pub struct Pages;

// Keep logical page boundaries stable, while allowing several adjacent pages
// per task. Bound scheduler traffic and leave spare tasks for uneven pages.
fn grain(len: usize) -> usize {
    (len / (rayon::current_num_threads() * 8)).max(1)
}

impl mw_power::PageExecutor for Pages {
    fn join<A: Send, B: Send>(
        &self,
        left: impl FnOnce() -> A + Send,
        right: impl FnOnce() -> B + Send,
    ) -> (A, B) {
        rayon::join(left, right)
    }

    fn generate<T: Send, F: Fn(usize) -> T + Sync + Send>(
        &self,
        len: usize,
        page_size: usize,
        f: F,
    ) -> Vec<T> {
        (0..len)
            .into_par_iter()
            .with_min_len(page_size.max(grain(len)))
            .map(f)
            .collect()
    }

    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        page_size: usize,
        f: F,
    ) {
        let batch = grain(data.len().div_ceil(page_size));
        data.par_chunks_mut(page_size)
            .with_min_len(batch)
            .enumerate()
            .for_each(|(i, page)| f(i * page_size, page));
    }
}

/// 单线程世界在调用现场执行同一组分页任务，不启用全局线程池。
pub struct SerialPages;

impl mw_power::PageExecutor for SerialPages {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        page_size: usize,
        f: F,
    ) {
        for (i, page) in data.chunks_mut(page_size).enumerate() {
            f(i * page_size, page);
        }
    }
}

/// 在宿主线程池内联合结算机器和方块电网。宿主另行登记方块放置规则。
pub fn wire_circuit(s: &mut mw_runtime::ModuleSet) {
    const PAGE_SIZE: usize = 512;
    s.coordinate_with_pool::<mw_mod_machine::MachineSystem, mw_mod_power::Blocks>(
        mw_mod_machine::MACHINE_ID,
        mw_mod_power::BLOCK_POWER_ID,
        |machines, blocks, now, pool| {
            if machines.circuit_time() == now {
                return (false, false);
            }
            let terminals = machines.shared_terminals();
            let paged = terminals.len() >= PAGE_SIZE;
            let changed = blocks.settle_shared(now, terminals, |nodes, factory| {
                machines.settle_shared_circuit(now, nodes, |plant| {
                    // 电网和负载借到同一工厂，沿用日照、燃料、储能与负载分配规则。
                    plant.exchange_grid(&mut factory.plant);
                    std::mem::swap(plant, &mut factory.plant);
                    if !paged {
                        factory.tick_to(now)
                    } else if let Some(pool) = pool {
                        pool.install(|| factory.tick_parallel(now, &Pages, PAGE_SIZE))
                    } else {
                        factory.tick_parallel(now, &SerialPages, PAGE_SIZE)
                    }
                    .expect("机器时钟单调");
                    plant.advance_to(now).expect("电网时钟单调");
                    std::mem::swap(plant, &mut factory.plant);
                    plant.exchange_grid(&mut factory.plant);
                });
            });
            (true, changed)
        },
    );
}

#[cfg(test)]
mod tests {
    use super::Pages;
    use mw_power::PageExecutor;
    use rayon::ThreadPoolBuilder;

    #[test]
    fn task_grain_preserves_page_offsets_tail_and_nested_order() {
        for n in [1, 2, 4, 8] {
            let pool = ThreadPoolBuilder::new().num_threads(n).build().unwrap();
            pool.install(|| {
                for len in [0, 1, 127, 1_025, 100_003] {
                    let mut rows = vec![usize::MAX; len];
                    Pages.for_each(&mut rows, 512, |start, page| {
                        assert_eq!(start % 512, 0);
                        assert_eq!(page.len(), (len - start).min(512));
                        let local = Pages.generate(page.len(), 32, |i| start + i);
                        page.copy_from_slice(&local);
                    });
                    assert!(rows.into_iter().eq(0..len));
                }
            });
        }
    }
}
