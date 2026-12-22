//! 要画能量特效的地方：单机读本机工厂，联机读各区块下发的光束中心格。

use crate::VoxelGame;
#[cfg(feature = "factory")]
use mw_scene::voxel::energy;
use mw_scene::voxel::energy::EnergyBeam;
use mw_world::ChunkPos;

impl VoxelGame {
    /// 记下联机区块里的光束中心格，空表表示这里没有了。
    pub fn set_remote_beams(&mut self, pos: ChunkPos, cores: Vec<[i32; 3]>) {
        let Some(state) = &mut self.remote_life else {
            return;
        };
        if cores.is_empty() {
            state.beams.remove(&pos);
        } else {
            state.beams.insert(pos, cores);
        }
    }

    /// 这一帧的能量光球和光束。
    pub fn energy_beams(&self) -> Vec<EnergyBeam> {
        #[cfg(feature = "factory")]
        {
            if let Some(state) = &self.remote_life {
                let cores = state.beams.values().flatten();
                return cores.flat_map(|&c| energy::star_forge(c)).collect();
            }
            if let Some(factory) = self.dim.simulation.state().factory.as_ref() {
                let cores = factory.star_forges.lit_cores().into_iter();
                return cores
                    .flat_map(|p| energy::star_forge([p.x, p.y, p.z]))
                    .collect();
            }
        }
        Vec::new()
    }
}
