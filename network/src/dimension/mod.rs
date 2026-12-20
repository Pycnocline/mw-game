//! 联机多维协议：请求里的维度作用域与服务端的维度门禁。
//!
//! 本模块只含纯数据、编解码和判定，不做网络读写，也不认识具体玩法。所有以维度为作用域的请求
//! 显式携带 [`DimScope`]（维度标识加单调递增的 `dim_epoch`），服务端不靠会话上下文推断维度。
//! 设计见 `docs/design/foundation/dimensions.md` 第 8 节。
//!
//! - `scope`：线缆编码与异步读取。
//! - `gate`：服务端按玩家记录当前维度与代次，判定写请求、读请求与切换。
#![deny(missing_docs)]

mod gate;
mod scope;

pub use gate::{DimGate, Rejection};
pub use mw_worldgen::dimension::DimensionId;
pub use scope::{DimScope, MAX_SCOPE_BYTES};
