//! 分段计量：墙钟耗时、分配次数与字节、进程峰值内存。

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

static COUNT: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);

pub struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        COUNT.fetch_add(1, Relaxed);
        BYTES.fetch_add(layout.size() as u64, Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        COUNT.fetch_add(1, Relaxed);
        BYTES.fetch_add(size as u64, Relaxed);
        System.realloc(ptr, layout, size)
    }
}

fn peak_mb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            let line = s.lines().find(|l| l.starts_with("VmHWM:"))?;
            line.split_whitespace().nth(1)?.parse::<u64>().ok()
        })
        .map_or(0, |kb| kb / 1024)
}

/// 跑一段并打印一行结果。
pub fn stage<T>(name: &str, run: impl FnOnce() -> T) -> T {
    let (count, bytes) = (COUNT.load(Relaxed), BYTES.load(Relaxed));
    let start = Instant::now();
    let out = run();
    let ms = start.elapsed().as_secs_f64() * 1000.;
    println!(
        "stage\t{name}\t{ms:.1}\t{}\t{}\t{}",
        COUNT.load(Relaxed) - count,
        (BYTES.load(Relaxed) - bytes) >> 20,
        peak_mb()
    );
    out
}
