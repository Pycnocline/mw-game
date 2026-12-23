//! 港口航线：两座码头结成一条航线，一艘货船来回跑，岸桥一箱一箱装卸。
//!
//! 只认坐标、货物编号和游戏时间，不读世界，不认识方块、电力、存档文件和画面。
//! 宿主把货放进码头的发货堆场、从到货堆场取走，按 [`Lanes::advance`] 推进，
//! 画面按 [`Voyage`] 插值画船。
//!
//! - 每件货只在一处：发货堆场、船上、到货堆场。
//! - 按固定 50 毫秒游戏刻推进，任意分步结果一致。
//! - 到货堆场满了，船就压在泊位上等，不丢货。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod lane;
mod port;
mod save;
mod ship;

pub use lane::{Lanes, LinkError, Voyage, MIN_LENGTH};
pub use port::{Pos, Stock, YARD};
pub use save::LoadError;
pub use ship::{BOX, HOLD, PATIENCE_MS};

/// 一刻的游戏时间，毫秒。
pub const TICK_MS: u64 = 50;
