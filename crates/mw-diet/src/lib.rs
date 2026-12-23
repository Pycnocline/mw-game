//! Game diet and deterministic local kitchen rules. The caller supplies
//! elapsed in-world time and commits the resulting buffs to the player.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556
#[macro_use]
mod dish_book;
pub mod bio_cls_dish_later_1;
pub mod bio_cls_dish_later_2;
pub mod bio_cls_dish_later_3;
pub mod bio_garden_and_dishes_1;
pub mod bio_garden_and_dishes_2;
pub mod bio_garden_and_dishes_3;
pub mod bio_garden_and_dishes_4;
mod buffs;
mod codec;
mod dish;
mod exhaust;
mod kitchen;
mod pacing;
mod plan;
mod save;
pub use buffs::*;
pub use dish::*;
pub use exhaust::*;
pub use kitchen::*;
pub use pacing::*;
pub use plan::*;
