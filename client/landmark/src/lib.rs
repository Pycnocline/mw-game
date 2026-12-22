//! 巨型建筑的远景：区块没载入的地方，照整座的方块清单画一份简化的，走多远都是完整的一座。
//!
//! 用法分两步，都由宿主每帧调用：
//! - [`Landmarks::follow`] 给出现在有哪些巨型建筑，每座一个名字加原点；新来的在后台线程要一次方块
//!   清单、算光照、建好两档粗网格，之后不再重建；
//! - [`Landmarks::frame`] 给出镜头位置和雾有多远，返回这一帧要画的、要换的网格。按世界区块分段，
//!   真区块已经上屏的那一段不画，两边不重叠。
//!
//! 清单是建筑刚落成的样子，玩家后来改过的地方要走近、真区块载入以后才看得见。
//!
//! 会转的部分（环、载具）自己有网格，只用这里的 [`detail`] 决定用哪一档、该不该画。本包不认识具体的
//! 建筑，不碰图形设备，不读也不改世界。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod detail;
mod mesh;
mod site;

pub use site::{Draw, Landmarks, Name};

/// 一座建筑的全部方块，世界坐标。
pub type Cells = Vec<(mw_world::BlockPos, mw_world::BlockId)>;
