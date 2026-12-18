//! 终局设备与电网的接线：把 `mw-endgame` 的规则核心接成 `mw_power::PowerClient`，
//! 储能塔接成电网里的一个储能。
//!
//! 本包只依赖 `mw-endgame` 与 `mw-power`，不读世界、不认识方块和物品；设备在世界里的
//! 位置、输入输出容器由上层（机器层、会话层）持有，经本包公开的计数接口出入。
//! 各设备的字节快照（`snapshot`/`restore`）由上层按方块位置存档。
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

mod bytes;
pub mod catalyst;
pub mod collector;
pub mod handle;
pub mod resolver;
pub mod site;
pub mod tower;

pub use catalyst::CatalystUnit;
pub use collector::CollectorUnit;
pub use handle::Handle;
pub use resolver::ResolverUnit;
pub use site::Site;
pub use tower::TowerSite;
