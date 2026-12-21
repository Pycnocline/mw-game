//! 路标接线：每个玩家一本路标簿，规则取自 `mw_items::tools_map_waypoints`，单机与服务端共用。
//!
//! 操作者从底座命令身份提取。命令是空白分隔的文本：
//! `add x y z 名称…` 新增（同名不分大小写则覆盖位置，返回新编号的小端四字节），
//! `remove 编号`、`remove_name 名称…` 删除，`beam 编号 0|1` 开关光柱，`team 编号 0|1` 设队伍可见，
//! `select 编号` 选作指南针目标（0 取消）。名称去掉控制字符后至多 [`NAME_MAX`] 个字，每人至多
//! [`BOOK_MAX`] 条。回家点不在这里：个人家归领地域，本域只管路标。
//! 存档域 `base:waypoints` 是新的，不读旧版 `waypoints.txt`。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod manifest;
mod store;
mod system;

pub use manifest::MANIFEST;
pub use system::{WaypointsSnapshot, BOOK_MAX, NAME_MAX, WAYPOINTS_ID};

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
