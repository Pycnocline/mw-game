//! 巨构停靠点：列出当前维度里各座巨构的停靠点，并把玩家送过去。
//!
//! 换算规则在 `mw-factory-host`。索引在本地工厂里，联机局地图上没有标记，用 `/dock` 传送。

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
        let Some(factory) = self.dim.simulation.state().factory.as_ref() else {
            return Vec::new();
        };
        factory
            .dock_spots()
            .into_iter()
            .map(|d| {
                let [x, y, z] = d.cell;
                DockPoint {
                    name_key: d.name_key,
                    feet: Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5),
                    up: Vec3::from_array(d.up.map(|v| v as f32)),
                    powered: d.powered,
                }
            })
            .collect()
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
