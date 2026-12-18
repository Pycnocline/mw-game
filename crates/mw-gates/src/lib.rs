//! 区域通行与领域隔离的纯规则。由调用方传入游戏时间和账面数量，不读时钟或库存。
#![forbid(unsafe_code)]
pub mod access;
pub mod address;
mod codec;
pub mod env;
pub mod link;
pub mod pocket;
pub mod realm;
pub mod station;

pub use access::*;
pub use address::*;
pub use env::*;
pub use link::*;
pub use pocket::*;
pub use realm::*;
pub use station::*;
