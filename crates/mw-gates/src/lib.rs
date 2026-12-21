//! 区域通行与领域隔离的纯规则。由调用方传入游戏时间和账面数量，不读时钟或库存。
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556
pub mod access;
pub mod address;
mod codec;
pub mod env;
pub mod link;
pub mod pocket;
pub mod pocket_alloc;
pub mod realm;
pub mod station;
pub mod world_gate_network;
pub mod world_gate_network_later;
pub mod world_gated_realm;
pub mod world_gated_realm_later;
pub mod world_region_access;
pub mod world_region_access_later;

pub use access::*;
pub use address::*;
pub use env::*;
pub use link::*;
pub use pocket::*;
pub use pocket_alloc::*;
pub use realm::*;
pub use station::*;
