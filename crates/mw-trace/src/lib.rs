//! 时间线录制：每个线程把“从何时到何时做了什么”写进自己的环形缓冲，随时可以取出最近几秒。
//!
//! ```
//! fn load(bytes: &[u8]) {
//!     mw_trace::zone!("载入区块", bytes.len());
//!     // ……离开作用域时自动记下这一段
//! }
//! ```
//!
//! - 只记录，不分析也不显示。文件格式见 [`Capture`]。
//! - 没打开编译特性 `record` 时，打点编译为空。打开后还要 [`set_recording`] 才开始记。
//! - 写的一方不加锁、不等待；读的一方发现记录被覆盖就丢掉它。
//! - 时间是本进程内的墙钟，只用于诊断，规则代码不得读取。

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod capture;
mod codec;
mod flight;
mod log;
mod recorder;
mod site;

pub use capture::{Capture, Kind, Record, SiteInfo, Thread};
pub use codec::DecodeError;
pub use flight::Flight;
pub use recorder::{
    capture, frame, now_ns, past, plot, recording, set_recording, Span, Track, AVAILABLE,
};
pub use site::Site;

/// 记下从这里到所在作用域结束的一段。第二个参数是附带的数字，如字节数、区块数。
#[macro_export]
macro_rules! zone {
    ($name:expr) => {
        $crate::zone!($name, 0)
    };
    ($name:expr, $arg:expr) => {
        let _zone = {
            static SITE: $crate::Site = $crate::Site::new($name, file!(), line!());
            $crate::Span::enter(&SITE, || $arg as u64)
        };
    };
}
