//! 方块拼成的载具：把一堆方块当成一个有重量、重心、浮力和升力的整体来推进。
//!
//! 方块一直存在载具自己静止的格子里，移动和翻滚都不改格子，只改 [`mw_motion::Pose`]。
//! 画面、站立、挖放和存档用这个姿态和格子即可，不需要知道物理怎么算。
//!
//! # 约定
//!
//! - 长度单位是格，时间是秒，质量以“一格水”为 1。载具前方是 -z。
//! - [`World::step`] 按固定步长推进，由宿主按游戏时间决定走几步；本包不读时钟。
//! - 地形经 [`Ground`] 只读访问，未加载的地方由宿主决定当实心还是空气，建议当实心。
//! - 撞碎的格子和断开的部分写进 [`Event`]，地形由宿主自己改，再调用 [`World::ground_changed`]。
//! - 位置用单精度算，离原点 [`FARTHEST`] 格以内才准；更远时宿主给每片区域一个自己的原点。
//! - 存档要存格子、[`World::pose`] 和 [`World::memory`] 三样。同样的输入逐步算出同样的结果，
//!   但读档后和一直没停的那份会慢慢分开，联机要以服务端发来的姿态为准。
//! - 求解器不出现在公开接口里，换掉它不影响使用方。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod advance;
mod body;
mod cell;
mod craft;
mod damage;
mod deck;
mod deck_solve;
mod dense;
mod drive;
mod grid;
mod roster;
mod sampling;
mod seal;
mod skin;
mod terrain;
mod tune;
mod wheel;
mod world;

pub use cell::{Cell, Cell3, Part, DIRS};
pub use craft::{CraftId, Memory, Status};
pub use deck::{DeckContactReport, RingDeck};
pub use drive::Controls;
pub use grid::{Grid, Mass};
pub use roster::{Refuse, FARTHEST, LONGEST, ROOMIEST};
pub use sampling::OriginAndCenter;
pub use seal::{rooms, Room};
pub use terrain::Ground;
pub use tune::Tune;
pub use wheel::Wheel;
pub use world::{Event, World};
