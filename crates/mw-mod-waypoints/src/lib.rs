//! 路标接线：每个玩家一本路标簿，规则取自 `mw_items::tools_map_waypoints`，单机与服务端共用。
//!
//! 操作者从底座命令身份提取。命令是空白分隔的文本：
//! `add x y z 名称…` 新增（同名不分大小写则覆盖位置，返回新编号的小端四字节），
//! `remove 编号`、`remove_name 名称…` 删除，`beam 编号 0|1` 开关光柱，`team 编号 0|1` 设队伍可见，
//! `select 编号` 选作指南针目标（0 取消），另有启用、颜色、图标、死亡点与维度（见 `state`）。
//! 名称去掉控制字符后至多 [`NAME_MAX`] 个字，每人至多 [`BOOK_MAX`] 条。个人家归领地域，
//! 本域的 `home` 只是没有领地域时的回退存储。`WaypointsSnapshot` 不依赖运行时，
//! 单机与服务端可直接持有它执行命令、读写存档。存档域 `base:waypoints` 不读旧版 `waypoints.txt`。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod manifest;
mod query;
mod state;
mod store;
mod system;
mod view;

pub use manifest::MANIFEST;
pub use query::Entry;
pub use state::{Meta, WaypointsSnapshot};
pub use system::WAYPOINTS_ID;
pub use view::{PlayerView, Point};

/// 单机与服务端把路标状态写进存档时用的域名（存档域名不许带冒号，所以不用 [`WAYPOINTS_ID`]）。
pub const STATE_DOMAIN: &str = "waypoints_state";

/// 名称的最大字数。
pub const NAME_MAX: usize = 24;
/// 每个玩家的路标条数上限（含死亡点，待平衡）。
pub const BOOK_MAX: usize = 64;
/// 每个玩家每个维度保留的死亡点个数（待平衡）。
pub const DEATH_KEEP: usize = 3;
/// 死亡点的名称前缀，后面接序号。
pub const DEATH_PREFIX: &str = "死亡点";
/// 命令没有指明维度时用的维度标识。
pub const DEFAULT_DIM: &str = "base:overworld";
/// 维度标识的最大字数。
pub const DIM_MAX: usize = 48;
/// 每个玩家最多记几个维度的家（待平衡）。
pub const HOME_MAX: usize = 16;

use mw_runtime::{BuildError, Builder, Module};

/// 路标模块：创建空的路标簿集合。
pub struct WaypointsModule;

impl Module for WaypointsModule {
    fn id(&self) -> &'static str {
        WAYPOINTS_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(system::Waypoints::default())
    }
}
