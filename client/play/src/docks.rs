//! 巨构停靠点：列出当前维度里各座巨构的停靠点，并把玩家送过去。
//!
//! 停靠点由结构蓝图声明（相对控制器、朝北时的偏移），这里按实际朝向换算到世界。
//! “通电”目前按整机是否成形判断。索引在本地工厂里，联机局没有，列表为空。

use crate::VoxelGame;
use glam::Vec3;

/// 世界里的一处停靠点。
#[derive(Clone, Debug, PartialEq)]
pub struct DockPoint {
    /// 显示名的语言键。
    pub name_key: &'static str,
    /// 脚底中心。
    pub feet: Vec3,
    /// 落地时哪边朝上。
    pub up: Vec3,
    /// 所在巨构是否通电。
    pub powered: bool,
}

impl VoxelGame {
    /// 当前维度里已知的全部停靠点。
    #[cfg(feature = "factory")]
    pub fn docks(&self) -> Vec<DockPoint> {
        use mw_mod_structure::{STAR_FORGE_DOCKS, STAR_FORGE_ID};
        let Some(factory) = self.dim.simulation.state().factory.as_ref() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (at, facing, powered) in factory.structures.tracked_of(STAR_FORGE_ID) {
            out.extend(STAR_FORGE_DOCKS.iter().map(|d| {
                let [x, y, z] = facing.rotate(d.at);
                DockPoint {
                    name_key: d.name_key,
                    feet: Vec3::new(
                        (at.x + x) as f32 + 0.5,
                        (at.y + y) as f32,
                        (at.z + z) as f32 + 0.5,
                    ),
                    up: Vec3::from_array(d.up.map(|v| v as f32)),
                    powered,
                }
            }));
        }
        out
    }

    /// 没有工厂的构建里没有巨构。
    #[cfg(not(feature = "factory"))]
    pub fn docks(&self) -> Vec<DockPoint> {
        Vec::new()
    }

    /// 传送到停靠点。创造身份随时可去；生存身份要求巨构通电，不通电返回 `false`。
    pub fn visit_dock(&mut self, dock: &DockPoint, creative: bool) -> bool {
        if !(creative || dock.powered) {
            return false;
        }
        self.teleport(dock.feet);
        true
    }
}
