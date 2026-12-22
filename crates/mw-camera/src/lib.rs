//! 监控探头的画面：视野范围、领地裁剪、画面编码与差量。
//!
//! 本包不依赖世界或任何玩法模块。调用方给出探头的位置与朝向、按格读方块的闭包和一份标记清单
//! （机器、在途货物、实体），本包算出视野盒、裁掉看不到的部分，编成二进制画面。
//!
//! - [`Volume`]：视野盒与格子序号。
//! - [`Scene`]：一次采样到的内容。
//! - [`Publisher`]：一台探头一个，持有上一帧，产出首帧与差量帧。
//! - [`Frame`]：线上格式，见 [`frame`] 模块文档。
#![warn(missing_docs)]

pub mod frame;
mod publish;
mod scene;
mod volume;

pub use frame::{Blocks, DecodeError, Frame, MAX_FRAME_BYTES};
pub use publish::{Publisher, FRAME_INTERVAL_MS};
pub use scene::status;
pub use scene::{Actor, ActorKind, Cargo, Machine, Scene};
pub use volume::{Facing, Volume};
