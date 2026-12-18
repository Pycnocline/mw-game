//! 库网：联网存储的无图形核心。通道分配、存储盘、优先级存取、外部容器、
//! 隔离口和供电，全部是整数计量，只依赖调用方给的游戏状态，不做任何随机或计时。
//!
//! 规则依据 `docs/design/logistics/storage-network.md` 与 `fluid-network.md`。
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

pub mod access;
pub mod card;
pub mod channels;
pub mod engine;
pub mod federation;
pub mod feed;
pub mod job;
pub mod media;
pub mod pattern;
pub mod plan;
pub mod pocket;
pub mod power;
pub mod processor;
pub mod restock;
pub mod roster;
mod routing;
pub mod terminal;
pub mod tunnel;
pub mod vault;
pub mod wireless;

/// 资源种类编号。物品和流体各有一套编号，用 [`media::Medium`] 区分。
pub type Key = u32;
/// 设备编号。同刻竞争一律按编号升序处理。
pub type DeviceId = u32;
/// 方块格坐标。
pub type Cell = [i32; 3];
