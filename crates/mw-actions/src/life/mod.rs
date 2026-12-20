//! 生命与世界类操作：开门、睡觉、死亡遗物、进食，以及体征与饮食的统一入口。
//!
//! 与 [`crate::base`] 并列：[`LifeViews`] / [`LifeStages`] / [`LifePlans`] 各自**组合**
//! 基础的 `BaseViews` / `BaseStages` / `BasePlans`，再加体征、饮食、环境三个域。
//! 这样不动基础五个操作的类型、操作表与回执，宿主对基础操作仍调 `run_base`，
//! 对本模块的操作调 [`run_life`]，提交调 [`commit_life`]。
//!
//! 每个操作的检查与应用顺序、守恒白名单见 [`table`]：
//!
//! | 操作 | 检查顺序 | 应用顺序 | 白名单 |
//! | --- | --- | --- | --- |
//! | 开门 | 地形 | 地形 | 无 |
//! | 睡觉 | 玩家、地形、环境 | 玩家、环境 | 无 |
//! | 死亡 | 体征、玩家、地形、容器 | 地形、容器、玩家、体征 | 无 |
//! | 进食 | 饮食、玩家 | 玩家、饮食 | `Consume` |
//! | 受伤 | 体征 | 体征 | 无 |
//! | 推进 | 体征、饮食 | 体征、饮食 | 无 |
//!
//! 死亡遗物只办一次：以体征记录的 `relic_done` 标记（见 `mw-mod-vitals` 的
//! `Op::MarkRelic`）为准，同一死亡序号再次请求为空操作（无写入、无账、无交接）。
//! 遗物箱按所选箱子方块的格数（铁箱 54、普通箱 27）装，放不下的留在背包。
//! 记账约定与基础一致：搬运改记为容器行与背包行对冲，不留铸造与销毁行。
//!
//! 回执首字节：11 开门、12 睡觉、13 死亡、14 进食、15 受伤、16 推进，
//! 其后内容见各操作模块，均为小端。

mod action;
mod commit;
mod die;
mod door;
mod eat;
mod output;
mod relic;
mod run;
mod sleep;
mod stages;
pub mod table;
pub use table::{spec, LifeSpec};
mod views;
mod vit;

pub use action::{LifeAction, LifeKind, LifeRequest};
pub use commit::{commit_life, LifeHosts};
pub use die::{DieMode, DieNote};
pub use relic::RelicPlan;
pub use run::run_life;
pub use stages::{LifePlans, LifeStages};
pub use views::LifeViews;
