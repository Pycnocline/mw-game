//! 巨构停靠点：列出当前维度里各座巨构的停靠点，并把玩家送过去。
//!
//! 换算规则在 `mw-factory-host`。联机局的传送由服务端做：客户端发 `/dock 序号`。

use crate::VoxelGame;
use glam::Vec3;

#[cfg(feature = "factory")]
fn points(spots: &[mw_factory_host::DockSpot]) -> Vec<DockPoint> {
    spots
        .iter()
        .zip(1..)
        .filter_map(|(d, number)| {
            let [x, y, z] = d.cell;
            Some(DockPoint {
                number,
                name_key: d.name_key()?,
                feet: Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5),
                up: Vec3::from_array(d.up.map(|v| v as f32)),
                powered: d.powered,
            })
        })
        .collect()
}

/// 世界里的一处停靠点。
#[derive(Clone, Debug, PartialEq)]
pub struct DockPoint {
    /// `/dock` 的序号，从 1 起。
    pub number: u32,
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
    /// 当前维度里已知的全部停靠点。联机时用服务端发来的那份。
    #[cfg(feature = "factory")]
    pub fn docks(&self) -> Vec<DockPoint> {
        if let Some(life) = &self.remote_life {
            return points(&life.marks.docks);
        }
        let factory = self.dim.simulation.state().factory.as_ref();
        factory.map_or_else(Vec::new, |f| points(&f.dock_spots()))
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
