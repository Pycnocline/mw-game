//! 自动玩家：不开窗口，像真人一样用键鼠输入和背包点选把一局生存从空手往后推，
//! 记下每一步花的游戏时间、点击次数、等待和卡住的原因。
//!
//! 规矩：只走玩家能走的入口（每帧输入、背包与容器动作、机器窗口上的按钮），不改世界、不发物品、
//! 不传送。看得见的矿才算知道，挖开以后才知道后面是什么。
//!
//! 分工：
//! - [`sources`] 把配方翻成做法，[`know`] 给每样东西估价；[`goals`] 是要依次做到的里程碑。
//! - [`bot`] 是身体，[`hands`] 是背包；[`path`] 找路，[`walk`] 照着走。
//! - [`sense`] 记见闻，[`sight`] 判断看不看得见；[`search`] 找东西，[`gather`] 挖。
//! - [`make`] 合成，[`furnace`] 烧炼，[`plant`] 摆设备，[`mold`] 想铸造的槽，[`power`] 接电，[`machine`] 用机器。
//! - [`fight`] 应付敌怪，[`night`] 过夜和收尸；[`diary`] 记账并写报告。
#![warn(missing_docs)]

pub mod bot;
pub mod diary;
pub mod fight;
mod foundry;
pub mod furnace;
pub mod gather;
pub mod goals;
pub mod hands;
pub mod know;
pub mod machine;
pub mod make;
pub mod mold;
pub mod night;
pub mod path;
pub mod plant;
pub mod power;
pub mod search;
pub mod sense;
pub mod sight;
pub mod sources;
mod stash;
mod swim;
pub mod walk;
mod wind;
