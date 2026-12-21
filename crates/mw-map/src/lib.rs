//! 俯视地图：按列记住地表、渲染成小地图与全屏地图的像素，并维护个人路标、死亡点、
//! 聊天坐标解析和只读叠加标记投影。
//!
//! 本包不依赖任何其他包。世界数据通过 [`MapSource`] 一列一列地读进来，调用方（桌面客户端的
//! `map_source`）负责把真实世界适配成它。勘探图层与知识等级归 `mw-survey`，宿主经
//! [`OverlayMarker`] 单向投影到地图上。渲染产出 RGBA 像素，怎么画到屏幕上不在本包里。
//! 地图永远是北在上，北为 -Z，东为 +X。

#![warn(missing_docs)]

pub mod cache;
pub mod column;
pub mod coords;
pub mod overlay;
pub mod palette;
pub mod render;
pub mod view;
pub mod waypoints;

pub use cache::MapCache;
pub use column::{Column, MapSource};
pub use coords::{parse_coords, CoordSpan};
pub use overlay::{MarkerKind, OverlayMarker};
pub use palette::color_of;
pub use render::{render, Image};
pub use view::Viewport;
pub use waypoints::{Waypoint, Waypoints};
