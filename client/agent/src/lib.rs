//! 无窗口代理宿主：不开窗口与图形设备，按固定步长推进 `mw-play` 一局游戏，
//! 通过 JSON 命令协议（标准输入输出脚本回放或遥测探针扩展）供自动化与 AI 代理驱动。
#![warn(missing_docs)]

pub mod action;
pub mod args;
pub mod command;
pub mod dispatch;
pub mod events;
pub mod goto;
pub mod input;
pub mod query;
pub mod scene_tools;
pub mod schemas;
pub mod session;
pub mod window;

pub use args::Args;
pub use dispatch::handle;
pub use schemas::tool_schemas;
pub use session::{OpenOptions, Session, DT};
pub use window::OpenWindow;
