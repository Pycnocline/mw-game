//! 按生态给水面网格标水色：在体素网格的顶点标志里写水色下标，着色器据此调色。
//!
//! 只包一层网格器，不改世界数据；远处的粗网格经 [`ChunkMesher::decorate`] 走同一处理。

use mw_world::{
    BlockAccess, BlockRegistry, ChunkMesh, ChunkMesher, ChunkPos, MeshDetail, WATER_TONE_SHIFT,
};
use mw_worldgen::climate::{Biome, ClimateSource, LatticeClimate};
use std::collections::HashMap;
use std::sync::Arc;

type Mesher = Arc<dyn ChunkMesher + Send + Sync>;

/// 水色下标：0 原色，1 热带青绿，2 沼泽浑绿，3 寒带深蓝。
fn tone(biome: Biome) -> u8 {
    use Biome::*;
    match biome {
        Rainforest | LavenderHills | FlowerPlain => 1,
        Wetland | SteamForest => 2,
        Tundra | Taiga | SnowRidge | Redwood => 3,
        _ => 0,
    }
}

struct WaterToned {
    inner: Mesher,
    seed: i64,
    /// 水的贴图编号，只改用它的顶点。
    texture: u32,
}

impl ChunkMesher for WaterToned {
    fn mesh_detail(
        &self,
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        chunk: ChunkPos,
        detail: MeshDetail,
    ) -> ChunkMesh {
        self.inner.mesh_detail(world, registry, chunk, detail)
    }

    fn decorate(&self, chunk: ChunkPos, mesh: &mut ChunkMesh) {
        let climate = LatticeClimate::default();
        let origin = chunk.origin();
        let mut columns = HashMap::new();
        for v in &mut mesh.translucent.vertices {
            if v.texture != self.texture {
                continue;
            }
            let column = (
                origin.x + v.pos[0].round() as i32,
                origin.z + v.pos[2].round() as i32,
            );
            let t = *columns.entry(column).or_insert_with(|| {
                let (x, z) = (i64::from(column.0), i64::from(column.1));
                tone(climate.biome(self.seed, x, z))
            });
            v.flags |= t << WATER_TONE_SHIFT;
        }
    }
}

/// 包上水色。注册表里没有水时原样返回。
pub(crate) fn wrap(inner: Mesher, registry: &dyn BlockRegistry, seed: i64) -> Mesher {
    let water = registry
        .lookup("base:water")
        .and_then(|id| registry.fluid(id))
        .and_then(|f| registry.fluid_kind(f.kind));
    match water {
        Some(kind) => Arc::new(WaterToned {
            texture: kind.texture,
            inner,
            seed,
        }),
        None => inner,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tones_fit_two_bits() {
        assert!(Biome::ALL.iter().all(|&b| tone(b) < 4));
        assert_eq!(tone(Biome::Meadow), 0);
    }
}
