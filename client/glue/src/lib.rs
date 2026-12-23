//! 游戏层（`mw-play`）和会话层（`mw-net`）之间的换算。桌面端与对照测试共用同一份，
//! 两个库本身互不依赖。
#![deny(missing_docs)]

mod command;
mod edit;
mod scene;

pub use command::session_cmd;
pub use edit::edit_cmd;
pub use scene::{remote_actor, scene_drop};
