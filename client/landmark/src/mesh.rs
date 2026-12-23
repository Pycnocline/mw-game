//! 在后台把一份方块清单建成两档粗网格。
use crate::{detail::STEPS, Cells};
use mw_scene::voxel::ChunkMesh;
use mw_stream::{mesh_part, SlotMap};
use mw_world::{
    BlockRegistry, Chunk, ChunkMesher, ChunkPos, FloodLight, LightEngine, LodMesher, World, AIR,
};
use std::collections::{BTreeMap, BTreeSet};

/// 建好的一座。
pub(crate) struct Built {
    /// 网格的区块坐标从这个区块算起，离原点再远精度也够。
    pub base: ChunkPos,
    /// [`STEPS`] 第二、第三档，键是离 `base` 几个区块。
    pub levels: [BTreeMap<[i32; 3], ChunkMesh>; 2],
}

/// 单独放在一片空地里算光照、建网格。没有方块时返回 `None`。
pub(crate) fn build(cells: &Cells, registry: &dyn BlockRegistry, slots: &SlotMap) -> Option<Built> {
    let own: BTreeSet<ChunkPos> = cells.iter().map(|(at, _)| at.chunk()).collect();
    let base = *own.first()?;
    let mut world = World::new();
    let around = |c: &ChunkPos| {
        let c = *c;
        (0..27).map(move |i| ChunkPos::new(c.x + i % 3 - 1, c.y + i / 3 % 3 - 1, c.z + i / 9 - 1))
    };
    for c in own.iter().flat_map(around).collect::<BTreeSet<_>>() {
        world.insert_chunk(c, Chunk::filled(AIR));
    }
    for &(at, id) in cells {
        world.set_block_with(at, id, registry);
    }
    FloodLight.update(&mut world, registry);
    let level = |step: i32| {
        let mesher = LodMesher::new(step);
        let mesh = |c: &ChunkPos| {
            let mesh = mesher.mesh(&world, registry, *c);
            let key = [c.x - base.x, c.y - base.y, c.z - base.z];
            let out = ChunkMesh {
                key: key.map(i64::from),
                // 同一段换档时要当成新内容重传。
                revision: step as u64,
                opaque: mesh_part(&mesh.opaque, &**slots, None),
                translucent: mesh_part(&mesh.translucent, &**slots, None),
                lamps: Vec::new(),
            };
            let empty = out.opaque.is_empty() && out.translucent.is_empty();
            (!empty).then_some((key, out))
        };
        own.iter().filter_map(mesh).collect()
    };
    Some(Built {
        base,
        levels: [level(STEPS[1]), level(STEPS[2])],
    })
}
