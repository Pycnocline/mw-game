//! 四个基础域（玩家、地形、容器、掉落）的接线：实现 [`crate::Wiring`]。
//!
//! 宿主无关、纯函数、不读时钟。宿主只需三步：
//! 1. 用各域的只读视图构造 [`BaseViews`]；
//! 2. 调 [`run_base`]（等价于 `run(&BaseWiring::default(), &views, &req)`）得到 [`crate::Outcome`]；
//! 3. 通过后按操作表顺序提交 [`BaseStages`]，见 [`commit`]。
//!
//! 每个域一个字段，后续波次只加字段，不用动态分发。
//!
//! 记账约定：玩家域的 `Give` 以 `Mint(Spawn)` 记账，`Take` 以 `Burn(Consume)` 记账。
//! 接线层按操作改记：破坏掉落改为 `Mint(BlockDrop)`；容器内容、地面拾取、箱包互转
//! 本质是搬运，去掉铸造与销毁行，改由容器与地面的行与背包行对冲。
//!
//! 面编号：0 为 +x，1 为 -x，2 为 +y，3 为 -y，4 为 +z，5 为 -z。

mod apply;
pub mod brk;
mod commit;
mod cursor;
pub mod disposal;
mod inv;
pub(crate) mod keys;
pub mod locks;
mod output;
mod pickup;
pub(crate) mod player_ops;
mod quick;
mod stages;
pub(crate) mod throw;
mod tools;
mod use_block;
mod views;
mod wiring;

pub use commit::{commit, BaseHosts};
pub use stages::{BasePlans, BaseStages, PlayerPlans};
pub use views::BaseViews;
pub use wiring::{run_base, BaseWiring};
