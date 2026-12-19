//! 计数分配器。只在窗口开启时累计，关闭时每次分配仅多一次原子读取。
//! 存活字节记窗口内的净变化：窗口前分配、窗口内释放的块会让它偏低，
//! 对“随时间持续上涨”的判断没有影响。
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering::Relaxed};

/// 包装系统分配器的计数器，由示例目标声明为全局分配器。
pub struct CountingAlloc;

static ON: AtomicBool = AtomicBool::new(false);
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicIsize = AtomicIsize::new(0);

/// 一个计数窗口的读数。
#[derive(Clone, Copy, Debug, Default)]
pub struct Counts {
    /// 窗口内的分配次数。
    pub allocs: u64,
    /// 窗口内累计分配的字节数。
    pub bytes: u64,
    /// 窗口内存活字节的净变化。
    pub live: i64,
}

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if ON.load(Relaxed) {
            ALLOCS.fetch_add(1, Relaxed);
            BYTES.fetch_add(layout.size() as u64, Relaxed);
            LIVE.fetch_add(layout.size() as isize, Relaxed);
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if ON.load(Relaxed) {
            LIVE.fetch_sub(layout.size() as isize, Relaxed);
        }
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new: usize) -> *mut u8 {
        if ON.load(Relaxed) {
            ALLOCS.fetch_add(1, Relaxed);
            BYTES.fetch_add(new as u64, Relaxed);
            LIVE.fetch_add(new as isize - layout.size() as isize, Relaxed);
        }
        unsafe { System.realloc(ptr, layout, new) }
    }
}

/// 清零并开始计数。
pub fn start() {
    ALLOCS.store(0, Relaxed);
    BYTES.store(0, Relaxed);
    LIVE.store(0, Relaxed);
    ON.store(true, Relaxed);
}

/// 当前窗口的读数，不停止计数。
pub fn read() -> Counts {
    Counts {
        allocs: ALLOCS.load(Relaxed),
        bytes: BYTES.load(Relaxed),
        live: LIVE.load(Relaxed) as i64,
    }
}

/// 停止计数并返回最终读数。
pub fn stop() -> Counts {
    ON.store(false, Relaxed);
    read()
}
