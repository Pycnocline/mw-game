//! 通用机柜在世界里的落点：哪些位置是机柜方块、每格插槽里装了什么、哪几格叠成一柜。
//!
//! 换算规则在 `mw-rack`。本包不认识方块表、背包、窗口和电网：调用方在放置和拆除时通知它，
//! 按物品名换成 [`Part`] 插拔，存取 [`Cabinets::save`] 给出的字节。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod codec;
mod part;
mod site;

pub use codec::LoadError;
pub use part::Part;
pub use site::{CabinetView, Cabinets, Refusal};
