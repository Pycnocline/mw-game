//! 网页控制台的指令与校验规则。身份、队伍档位、目标归属及游戏规则由接线层提供。
//! 所有时刻使用调用方传入的整数毫秒，票据值也由外部生成。
#![forbid(unsafe_code)]
mod codec;
mod command;
mod ledger;
mod limits;
mod roles;
mod tickets;

pub use codec::DecodeError;
pub use command::*;
pub use ledger::*;
pub use limits::*;
pub use roles::*;
pub use tickets::*;
