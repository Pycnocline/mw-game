//! 附着空间里的方块：存放、成批搬运和存档。
//!
//! 大环、载具这类空间各有一套自己的方块格子，和主世界互不相干。本包保管这些格子，不认识
//! 空间怎么动、玩家、机器内容和图形，尚未接入游戏。坐标换算见 `mw-space`。
//!
//! # 约定
//!
//! - 每个空间有一个不重复使用的编号 [`SpaceKey`]。空间里没放过方块的地方是空气，不是“未加载”。
//! - 大环的格子首尾相接，见 [`Wrap`]。所有读写都先把坐标归到一圈以内。
//! - 每次改动都能用 [`Space::take_changes`] 取到，供重量、外形这类派生数据更新。
//! - 成批搬运要么全部完成，要么世界和空间都不变。箱子、机器的内容不归本包管，搬运返回
//!   [`Moved`] 清单，由持有内容的系统照着改位置。清单要在分派世界的方块变更事件之前处理，
//!   否则容器会以为自己被拆掉而把东西撒出来。
//! - [`Space::pack`] 把一个空间的方块打成一段字节，联机时发给客户端。
//! - 每个空间可带一段附加数据 [`Space::note`]，本包原样保存，不解读。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod carry;
mod pack;
mod save;
mod space;
mod spaces;

pub use carry::{CarryError, Moved, Place};
pub use save::{SaveLedger, DOMAIN};
pub use space::{Change, Snapshot, Space, Wrap, LIMIT};
pub use spaces::{SpaceKey, Spaces};
