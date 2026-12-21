//! 观察式引导与奖励账本。调用方负责把账本变更与背包、仓库写入一起提交。
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

pub mod bag;
pub mod coin;
pub mod guide;
mod page;
pub mod quest;
pub mod rng;
mod save;
pub mod tools_coin_exchange_later;
pub mod tools_quest_guidance;
pub mod tools_quest_guidance_later;
pub mod tools_reward_bags_later;
pub mod trophy;

pub use bag::*;
pub use coin::*;
pub use guide::*;
pub use quest::*;
pub use rng::judge;
pub use trophy::*;

pub const EXCHANGE_JSON: &str = include_str!("../data/exchange.json");
pub const BAGS_JSON: &str = include_str!("../data/bags.json");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataError(pub String);

impl std::fmt::Display for DataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for DataError {}
impl From<serde_json::Error> for DataError {
    fn from(e: serde_json::Error) -> Self {
        Self(e.to_string())
    }
}
