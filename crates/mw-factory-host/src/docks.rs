//! 巨构停靠点换算到世界。单机的地图传送与服务端的 `/dock` 共用。
//!
//! 停靠点由结构蓝图声明（相对控制器、朝北时的偏移），这里按实际朝向换算。
//! “通电”目前按整机是否成形判断。

use crate::FactoryState;
use mw_mod_structure::{STAR_FORGE_DOCKS, STAR_FORGE_ID};

/// 世界里的一处停靠点。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DockSpot {
    /// 显示名的语言键。
    pub name_key: &'static str,
    /// 脚所在的格。
    pub cell: [i32; 3],
    /// 落地时哪边朝上。
    pub up: [i32; 3],
    /// 所在巨构是否通电。
    pub powered: bool,
}

impl FactoryState {
    /// 已知的全部停靠点，顺序稳定。
    pub fn dock_spots(&self) -> Vec<DockSpot> {
        let mut out = Vec::new();
        for (at, facing, powered) in self.structures.tracked_of(STAR_FORGE_ID) {
            out.extend(STAR_FORGE_DOCKS.iter().map(|d| {
                let [x, y, z] = facing.rotate(d.at);
                DockSpot {
                    name_key: d.name_key,
                    cell: [at.x + x, at.y + y, at.z + z],
                    up: d.up,
                    powered,
                }
            }));
        }
        out
    }
}
