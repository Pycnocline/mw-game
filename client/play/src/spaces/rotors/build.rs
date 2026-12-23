//! 在后台建一道斜环的各档网格。
use super::{Cells, Levels, Look};
use mw_landmark::detail::STEPS;
use mw_scene::voxel::ChunkMesh;
use mw_stream::{mesh_part, SlotMap};
use mw_world::{
    BlockPos, Chunk, ChunkMesher, ChunkPos, FloodLight, GreedyMesher, LightEngine, LodMesher,
    Registry, World, AIR,
};
use std::collections::BTreeSet;
use std::sync::mpsc::sync_channel;
use std::sync::Arc;

/// 单独放在一片空地里算光照、建网格。
fn mesh(cells: &Cells, registry: &Registry, slots: &SlotMap) -> Levels {
    let own: BTreeSet<ChunkPos> = cells
        .iter()
        .map(|&([x, y, z], _)| BlockPos::new(x, y, z).chunk())
        .collect();
    let mut world = World::new();
    let around = |c: &ChunkPos| {
        let c = *c;
        (0..27).map(move |i| ChunkPos::new(c.x + i % 3 - 1, c.y + i / 3 % 3 - 1, c.z + i / 9 - 1))
    };
    for c in own.iter().flat_map(around).collect::<BTreeSet<_>>() {
        world.insert_chunk(c, Chunk::filled(AIR));
    }
    for &([x, y, z], id) in cells {
        world.set_block_with(BlockPos::new(x, y, z), id, registry);
    }
    FloodLight.update(&mut world, registry);
    let part = |c: &ChunkPos, step: i32| {
        let mesh = if step == 1 {
            let mut mesh = GreedyMesher.mesh(&world, registry, *c);
            GreedyMesher.decorate(*c, &mut mesh);
            mesh
        } else {
            LodMesher::new(step).mesh(&world, registry, *c)
        };
        ChunkMesh {
            key: [i64::from(c.x), i64::from(c.y), i64::from(c.z)],
            // 换档时同一段要当成新内容重传。
            revision: step as u64,
            // 移动的灯还不投影子。
            lamps: Vec::new(),
            opaque: mesh_part(&mesh.opaque, &**slots, None),
            translucent: mesh_part(&mesh.translucent, &**slots, None),
        }
    };
    STEPS.map(|step| own.iter().map(|c| part(c, step)).collect())
}

pub(super) fn begin(cells: Cells, registry: Arc<Registry>, slots: Option<SlotMap>) -> Look {
    let Some(slots) = slots else {
        return Look::Failed;
    };
    let (send, done) = sync_channel(1);
    // 发不出去说明这局已经关了，没人要结果。
    let job = move || drop(send.send(mesh(&cells, &registry, &slots)));
    let thread = std::thread::Builder::new().name("rotor-mesh".into());
    match thread.spawn(job) {
        Ok(_) => Look::Building(done),
        Err(e) => {
            eprintln!("建斜环网格的线程起不来：{e}");
            Look::Failed
        }
    }
}
