//! 要画能量特效的地方。只有本机跑工厂的单机局知道；远程联机暂时没有。

use crate::VoxelGame;
#[cfg(feature = "factory")]
use mw_scene::voxel::energy;
use mw_scene::voxel::energy::EnergyBeam;

impl VoxelGame {
    /// 这一帧的能量光球和光束。
    pub fn energy_beams(&self) -> Vec<EnergyBeam> {
        #[cfg(feature = "factory")]
        if let Some(factory) = self.dim.simulation.state().factory.as_ref() {
            return factory
                .star_forges
                .lit_cores()
                .into_iter()
                .flat_map(|p| energy::star_forge([p.x, p.y, p.z]))
                .collect();
        }
        Vec::new()
    }
}
