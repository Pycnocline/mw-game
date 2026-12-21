//! 零散条目组：合并台、析谐炉投料、资料机、恒流水罐、共享箱、谐场核、中继口、定时臂、
//! 复制舱，以及谐量信号与失稳处置。数值只取登记册说明列；提议项在分片里标 `provisional`。
//! 纯整数，时间由宿主传入。

mod devices;
mod signals;

pub use devices::*;
pub use signals::*;
