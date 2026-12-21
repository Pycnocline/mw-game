//! 浏览器里的离线预演：C 接口，不需要 `wasm-bindgen`，接线见 `web/rehearsal-worker.js`。
//!
//! 调用顺序：`rh_alloc` 取缓冲区并写入字节，`rh_load` 装快照，`rh_change` 试改动，
//! `rh_run` 推进，`rh_report` 取结果。返回 0 表示失败，原因和结果一样从
//! `rh_out_ptr`、`rh_out_len` 读（UTF-8）。
#![warn(missing_docs)]

mod json;
mod session;

use session::Session;
use std::cell::RefCell;

thread_local! {
    static SESSION: RefCell<Session> = RefCell::new(Session::default());
}

fn with<R>(f: impl FnOnce(&mut Session) -> R) -> R {
    SESSION.with(|s| f(&mut s.borrow_mut()))
}

/// 准备一个 `len` 字节的输入缓冲区。
#[no_mangle]
pub extern "C" fn rh_alloc(len: usize) -> *mut u8 {
    with(|s| {
        s.input = vec![0; len];
        s.input.as_mut_ptr()
    })
}

/// 用输入缓冲区里的快照开始一次预演。
#[no_mangle]
pub extern "C" fn rh_load() -> u32 {
    with(Session::load)
}

/// 用输入缓冲区里的 JSON 改动试一次。
#[no_mangle]
pub extern "C" fn rh_change() -> u32 {
    with(Session::change)
}

/// 往后推进 `ms` 毫秒，每步 `step_ms`。
#[no_mangle]
pub extern "C" fn rh_run(ms: u32, step_ms: u32) -> u32 {
    with(|s| s.run(u64::from(ms), u64::from(step_ms)))
}

/// 把当前概况写成 JSON。
#[no_mangle]
pub extern "C" fn rh_report() -> u32 {
    with(Session::report)
}

/// 输出缓冲区起点。
#[no_mangle]
pub extern "C" fn rh_out_ptr() -> *const u8 {
    with(|s| s.output.as_ptr())
}

/// 输出缓冲区长度。
#[no_mangle]
pub extern "C" fn rh_out_len() -> usize {
    with(|s| s.output.len())
}
