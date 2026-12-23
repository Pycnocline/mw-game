//! 库网：联网存储的无图形核心。通道分配、存储盘、优先级存取、外部容器、
//! 隔离口和供电，全部是整数计量，只依赖调用方给的游戏状态，不做任何随机或计时。
//!
//! 规则依据 `docs/design/logistics/storage-network.md` 与 `fluid-network.md`。
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

pub mod access;
pub mod bulk;
pub mod card;
pub mod channels;
pub mod codec;
pub mod compute;
pub mod dispatch;
pub mod engine;
pub mod federation;
pub mod feed;
pub mod index;
pub mod job;
pub mod media;
mod ores;
use mw_coord::Coord;
pub use ores::vault_ores;
pub mod pattern;
pub mod plan;
pub mod pocket;
pub mod power;
pub mod processor;
pub mod restock;
mod rings;
pub mod roster;
mod routing;
pub mod terminal;
pub mod tunnel;
pub mod vault;
pub mod vault_blocks;
mod vault_table;
pub mod wireless;

pub use vault_blocks::{register_vault_blocks, vault_block_names};

/// 资源种类编号。物品和流体各有一套编号，用 [`media::Medium`] 区分。
pub type Key = u32;
/// 设备编号。同刻竞争一律按编号升序处理。
pub type DeviceId = u32;
/// 方块格坐标。
pub type Cell = [Coord; 3];

/// 在基础沙盒之后追加库网物品和配方，其加工原料来自工厂。全部内容装入后由宿主统一解析引用。
pub fn append_items(catalog: &mut mw_items::Catalog) -> Result<(), mw_items::DataError> {
    catalog.append(
        include_str!("../data/vault_items.json"),
        include_str!("../data/vault_recipes.json"),
    )
}
