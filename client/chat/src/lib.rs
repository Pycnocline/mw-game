//! 聊天框与斜杠命令：消息记录、输入行编辑、命令解析和补全。
//!
//! 本包只依赖 `mw-core` 提供的本地化接口，不碰窗口、世界和玩家。输入是抽象的 [`ChatKey`] 与文本，
//! 输出是 [`Submitted`]：一句聊天、一条解析好的 [`Command`] 或一条错误提示。
//! 命令怎么在游戏里生效由调用方决定（桌面客户端的 `chat_exec`），这里只定义“说了什么”。
//!
//! 命令表在 [`spec`]，新增命令要同时改 [`command`]、[`parse`] 和 [`spec`] 三处，测试会核对三者一致。

pub mod chat;
pub mod command;
pub mod complete;
pub mod edit;
mod edit_parse;
mod edit_suggest;
pub mod forceload;
pub mod i18n;
pub mod input;
pub mod log;
pub mod parse;
pub mod spec;
mod suggest;

pub use chat::{Chat, ChatKey, Submitted};
pub use command::{
    Cheat, Command, Coord, GameMode, RingCmd, RingOp, TimeOp, TimeValue, TpTarget, WaypointOp,
};
pub use complete::{Hint, Names};
pub use edit::{EditBrushCmd, EditCmd};
pub use forceload::{ForceloadOp, ForceloadRemove};
pub use input::InputLine;
pub use log::{ChatLog, Kind, Line};
pub use mw_cheats::Done;
pub use mw_core::names;
pub use parse::parse;
pub use spec::{suggest, Spec, SPECS};
