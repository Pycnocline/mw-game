//! 供无窗口运行器和共网基准共用的宿主分页执行器。
#![deny(missing_docs)]
#![forbid(unsafe_code)]

use rayon::prelude::*;

/// 必须在宿主线程池的 `install` 回调内使用。所有页共用当前线程预算。
pub struct Pages;

impl mw_power::PageExecutor for Pages {
    fn generate<T: Send, F: Fn(usize) -> T + Sync + Send>(
        &self,
        len: usize,
        page_size: usize,
        f: F,
    ) -> Vec<T> {
        (0..len)
            .into_par_iter()
            .with_min_len(page_size)
            .map(f)
            .collect()
    }

    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        page_size: usize,
        f: F,
    ) {
        data.par_chunks_mut(page_size)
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
