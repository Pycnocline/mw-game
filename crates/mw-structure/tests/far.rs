//! 离原点很远时，多方块成形、拆散、区块流出流入的事件要和原点处一样（Issue #2474）。

use mw_structure::{Blueprint, StructureEvent, Structures};
use mw_world::{
    from_i64, BlockDef, BlockPos, Chunk, ChunkPos, Coord, Registry, World, WorldEvent, AIR,
};

/// 伸到两个区块以外的长臂，加一格反方向的。
const ARM: &str = r#"{"id":"arm","controllers":["base:ctl"],"cells":[
  {"at":[19,0,0],"blocks":["base:shell"]},{"at":[0,0,-1],"blocks":["base:shell"]}]}"#;

fn far() -> impl Iterator<Item = Coord> {
    [
        2_000_000_000,
        (1 << 31) + 4096,
        -(1 << 31) - 4096,
        99_900_000_000,
        -99_900_000_000,
    ]
    .into_iter()
    .filter_map(from_i64)
}

/// 每条事件写成“控制器相对 `off` 的位置、成形还是散架”。
fn trace(off: Coord, large: bool) -> Vec<String> {
    let mut reg = Registry::new();
    let ctl = reg.register(BlockDef::solid("base:ctl", 1)).unwrap();
    let shell = reg.register(BlockDef::solid("base:shell", 2)).unwrap();
    let mut s = Structures::default();
    if large {
        s.set_incremental_threshold(0);
    }
    s.add_blueprint(Blueprint::from_json(ARM, &reg).unwrap());
    let home = BlockPos::new(off, 0, off);
    let mut world = World::new();
    for x in -1..3 {
        for z in -1..1 {
            let c = home.chunk();
            world.insert_chunk(ChunkPos::new(c.x + x, 0, c.z + z), Chunk::filled(AIR));
        }
    }
    let end = home.offset([19, 0, 0]);
    let mut out = Vec::new();
    let mut settle = |world: &mut World, note: &str| {
        let events = world.pending_events().to_vec();
        world.drain_events();
        let mut got = Vec::new();
        for e in &events {
            got.extend(match *e {
                WorldEvent::ChunkLoaded(c) => s.on_chunks_loaded(world, &[c]),
                WorldEvent::ChunkUnloaded(c) => {
                    s.on_chunk_unloaded(world, c);
                    Vec::new()
                }
                _ => s.on_events(world, std::slice::from_ref(e)),
            });
        }
        for e in got {
            let (at, what) = match e {
                StructureEvent::Formed { controller, .. } => (controller, "成形"),
                StructureEvent::Changed { controller, .. } => (controller, "变了"),
                StructureEvent::Broken { controller, .. } => (controller, "散架"),
                other => panic!("没料到的事件 {other:?}"),
            };
            out.push(format!(
                "{note} {} {} {} {what}",
                at.x - off,
                at.y,
                at.z - off
            ));
        }
    };
    world.set_block(home, ctl);
    world.set_block(home.offset([0, 0, -1]), shell);
    settle(&mut world, "缺长臂");
    world.set_block(end, shell);
    settle(&mut world, "补长臂");
    world.set_block(end, AIR);
    settle(&mut world, "拆长臂");
    let arm = world.remove_chunk(end.chunk()).unwrap();
    settle(&mut world, "流出");
    world.insert_chunk(end.chunk(), arm);
    world.set_block(end, shell);
    settle(&mut world, "流入补上");
    out
}

#[test]
fn structures_form_and_break_as_at_the_origin() {
    for large in [false, true] {
        let near = trace(0, large);
        assert!(near.iter().any(|e| e.ends_with("0 0 0 成形")), "{near:?}");
        assert!(near.iter().any(|e| e.ends_with("0 0 0 散架")), "{near:?}");
        for off in far() {
            assert_eq!(trace(off, large), near, "{off}");
        }
    }
}
