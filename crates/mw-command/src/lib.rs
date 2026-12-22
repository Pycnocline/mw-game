//! 指挥台俯视指挥的纯规则：镜头、屏幕射线、框选与区域标记。
//!
//! 不读世界、不画画面、不认按键。宿主负责把输入翻成这里的调用，用射线在自己的世界里找到
//! 落点方块，再把格子交回来。以后的施工单也放在这个包里，单机与服务端共用。
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod rig;
mod select;

/// 指挥台方块名。
pub const POST_BLOCK: &str = "base:command_post";

pub use rig::{Rig, FOV_DEGREES, MAX_DISTANCE, MIN_DISTANCE, TILTED_PITCH, TOP_PITCH};
pub use select::{Area, Marks, MAX_MARKS, MAX_SIDE};
