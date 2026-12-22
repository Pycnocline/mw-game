//! 按生态给水面网格标水色：在体素网格的顶点标志里写水色下标，着色器据此调色。
//! 单机按种子算，联机用服务端随区块发来的表（客户端拿不到种子）。
//!
//! 只包一层网格器，不改世界数据；远处的粗网格经 [`ChunkMesher::decorate`] 走同一处理。

use mw_world::{
    water_tone_at, BlockAccess, BlockRegistry, ChunkMesh, ChunkMesher, ChunkPos, ChunkSource,
    MeshDetail, WaterTones, WATER_TONE_SHIFT,
};
use mw_worldgen::water_tone::chunk_water_tones;
use std::sync::Arc;

type Mesher = Arc<dyn ChunkMesher + Send + Sync>;
type Tones = Box<dyn Fn(ChunkPos) -> Option<WaterTones> + Send + Sync>;

struct WaterToned {
    inner: Mesher,
    tones: Tones,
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
        self.inner.decorate(chunk, mesh);
        let vertices = &mut mesh.translucent.vertices;
        if !vertices.iter().any(|v| v.texture == self.texture) {
            return;
        }
        let Some(tones) = (self.tones)(chunk) else {
            return;
        };
        for v in vertices.iter_mut().filter(|v| v.texture == self.texture) {
            let t = water_tone_at(&tones, v.pos[0].round() as i32, v.pos[2].round() as i32);
            v.flags = v.flags & !(3 << WATER_TONE_SHIFT) | t << WATER_TONE_SHIFT;
        }
    }
}

fn wrap_with(inner: Mesher, registry: &dyn BlockRegistry, tones: Tones) -> Mesher {
    let water = registry
        .lookup("base:water")
        .and_then(|id| registry.fluid(id))
        .and_then(|f| registry.fluid_kind(f.kind));
    match water {
        Some(kind) => Arc::new(WaterToned {
            texture: kind.texture,
            inner,
            tones,
        }),
        None => inner,
    }
}

/// 单机：按世界种子现算。注册表里没有水时原样返回。
pub(crate) fn wrap(inner: Mesher, registry: &dyn BlockRegistry, seed: i64) -> Mesher {
    wrap_with(
        inner,
        registry,
        Box::new(move |c| chunk_water_tones(seed, c)),
    )
}

/// 联机：读区块来源里服务端给的表。
pub(crate) fn wrap_remote(
    inner: Mesher,
    registry: &dyn BlockRegistry,
    source: Arc<dyn ChunkSource + Send + Sync>,
) -> Mesher {
    wrap_with(inner, registry, Box::new(move |c| source.water_tones(c)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{Chunk, FaceCullMesher, World};
    use mw_worldgen::Palette;

    /// 单机包了两层，外层没有服务端的表；里层按种子算的水色要留得住。
    #[test]
    fn tones_from_the_seed_survive_a_source_without_a_table() {
        let mut names = mw_world::Registry::new();
        let water = Palette::register(&mut names).unwrap().water;
        // 每字节两列，整块同一种水色。
        let tinted = |tone: u8| -> Tones { Box::new(move |_| Some([tone * 17; 128])) };
        let at = ChunkPos::new(0, 0, 0);
        let mut world = World::new();
        world.insert_chunk(at, Chunk::default());
        world.set_block(mw_world::BlockPos::new(4, 4, 4), water);
        let seen = |outer: Tones| {
            let inner = wrap_with(Arc::new(FaceCullMesher), &names, tinted(2));
            let mesher = wrap_with(inner, &names, outer);
            let mut mesh = mesher.mesh(&world, &names, at);
            mesher.decorate(at, &mut mesh);
            let v = mesh.translucent.vertices[0];
            v.flags >> WATER_TONE_SHIFT & 3
        };
        assert_eq!(seen(Box::new(|_| None)), 2);
        assert_eq!(seen(tinted(1)), 1);
    }
}
