//! 只在基准计时，记录每轮分页任务从发出到全部返回的墙钟时间。
use mw_headless::Pages;
use mw_power::PageExecutor;
use std::sync::Mutex;
use std::time::Instant;

pub(super) struct Trace(Mutex<Vec<u128>>);

impl Trace {
    pub(super) fn new() -> Self {
        Self(Mutex::new(Vec::with_capacity(8)))
    }

    pub(super) fn finish(self) -> String {
        self.0
            .into_inner()
            .unwrap()
            .iter()
            .map(u128::to_string)
            .collect::<Vec<_>>()
            .join(",")
    }

    fn timed<T>(&self, operation: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let result = operation();
        self.0.lock().unwrap().push(start.elapsed().as_nanos());
        result
    }
}

impl PageExecutor for Trace {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        page_size: usize,
        f: F,
    ) {
        self.timed(|| Pages.for_each(data, page_size, f));
    }

    fn generate<T: Send, F: Fn(usize) -> T + Sync + Send>(
        &self,
        len: usize,
        page_size: usize,
        f: F,
    ) -> Vec<T> {
        self.timed(|| Pages.generate(len, page_size, f))
    }
}

pub(super) fn summarize(mut samples: [Vec<u128>; 4]) {
    let mut single = 0.0;
    for (times, threads) in samples.iter_mut().zip(super::THREADS) {
        times.sort_unstable();
        let middle = times.len() / 2;
        let median = (times[(times.len() - 1) / 2] + times[middle]) as f64 / 2.0;
        if threads == 1 {
            single = median;
        }
        let speedup = single / median;
        println!(
            "summary threads={threads} min_ns={} median_ns={median} max_ns={} speedup={speedup:.3} efficiency={:.3}",
            times[0], times[times.len() - 1], speedup / threads as f64
        );
    }
}
