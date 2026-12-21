//! 玩家勘测图层、知识等级、探测器扫描、勘测卷与只读查询。
//! 个人路标、死亡点、聊天坐标解析与地表瓦片缓存统一归 `mw-map`。
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556
mod layer;
mod persist;
mod query;
mod scan;
mod seen;
pub mod world_survey_map;
pub mod world_survey_map_later;

pub use layer::*;
pub use persist::{SurveySave, DOMAIN};
pub use query::*;
pub use scan::*;
pub use seen::*;
