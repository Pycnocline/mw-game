//! 玩家勘测图层、路标和只读查询。数据来源由调用方提供，查询不加载区块或推进设备。
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556
mod book;
mod coords;
mod layer;
mod persist;
mod query;
mod scan;
mod tiles;

pub use book::*;
pub use coords::*;
pub use layer::*;
pub use persist::{SurveySave, TileSave, DOMAIN, TILE_DOMAIN};
pub use query::*;
pub use scan::*;
pub use tiles::*;
