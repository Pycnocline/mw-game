//! 时间线录制的开关：随开发者探针一起打开，卡顿时自动存下前后几秒。
//!
//! 文件在探针目录的 `trace` 子目录下，见 `docs/guides/devtools.md`。

use mw_telemetry::trace::{self, Flight};
use std::sync::{Mutex, OnceLock};

/// 超过这么多毫秒的一帧算卡顿，约等于连丢两帧。
const HITCH_MS: u32 = 50;
/// 最多留最近几份，每份几百 KB 到几 MB。
const KEEP: usize = 8;

static FLIGHT: OnceLock<Mutex<Flight>> = OnceLock::new();

/// 没编译录制时什么也不做。
pub fn start() {
    if !trace::AVAILABLE {
        return;
    }
    trace::set_recording(true);
    let dir = mw_telemetry::probe::default_dir().join("trace");
    let meta = vec![("版本".to_owned(), crate::build_tag())];
    let _ = FLIGHT.set(Mutex::new(Flight::new(dir, HITCH_MS, KEEP, meta)));
}

/// 每帧展示后调用一次。
pub fn frame() {
    if let Some(mut flight) = FLIGHT.get().and_then(|f| f.lock().ok()) {
        flight.frame(trace::frame());
    }
}
