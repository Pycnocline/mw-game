//! 世界里的掉落物：从方块、机器、死亡或玩家手里落到地上的物品堆。
//!
//! 本 crate 只管掉落物自己的规则：受重力、被水流推、被玩家吸附拾取、相邻同类合并、
//! 久了消失、能存进字节。它不认识世界和背包，只通过两个很小的接口交换数据：
//! [`Field`]（脚下的世界：哪格是实心、哪格有水、水往哪流）和拾取时给的 `accept` 回调
//! （背包能收下多少）。地形线程（重力方块碎裂）、生命线程（死亡掉落）、机器和玩家丢物品，
//! 都只调用 [`Drops::spawn`] 或 [`Drops::scatter`]。
//!
//! 位置单位是格，一格一米。

mod bytes;
mod drops;
mod keyed;
mod merge;
mod physics;

pub use bytes::DecodeError;
pub use drops::{Drops, ItemDrop, Params};
pub use physics::Field;
