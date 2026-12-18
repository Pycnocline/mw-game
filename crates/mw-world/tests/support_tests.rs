use mw_world::*;

const STONE: BlockId = BlockId(1);
const FLOWER: BlockId = BlockId(2);
const SLAB: BlockId = BlockId(3);

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r.register(BlockDef {
        opaque: false,
        solid: false,
        needs_support: true,
        ..BlockDef::solid("base:flower", 2)
    })
    .unwrap();
    let mut slab = BlockDef::solid("base:slab", 3);
    slab.shape = Shape::Boxes(vec![Aabb::new([0; 3], [32, 16, 32])].into());
    r.register(slab).unwrap();
    r
}

/// y < 8 是石头的地面。
fn world() -> World {
    let mut w = World::new();
    for z in -1..=1 {
        for x in -1..=1 {
            for y in -1..=1 {
                w.insert_chunk(ChunkPos::new(x, y, z), Chunk::default());
            }
        }
    }
    for z in -16..16 {
        for x in -16..16 {
            for y in -16..8 {
                w.set_block(BlockPos::new(x, y, z), STONE);
            }
        }
    }
    w.drain_events();
    w
}

fn run(w: &mut World, r: &Registry, s: &mut Support) -> Vec<Broke> {
    let ev = w.drain_events();
    s.observe(&ev);
    s.step(w, r, 256)
}

#[test]
fn a_flower_drops_when_the_ground_under_it_is_dug_out() {
    let (r, mut w, mut s) = (registry(), world(), Support::new());
    let (ground, flower) = (BlockPos::new(2, 7, 2), BlockPos::new(2, 8, 2));
    w.set_block(flower, FLOWER);
    assert!(run(&mut w, &r, &mut s).is_empty(), "有支撑时不动");
    w.set_block(ground, AIR);
    let broke = run(&mut w, &r, &mut s);
    assert_eq!(
        broke,
        vec![Broke {
            at: flower,
            block: FLOWER
        }]
    );
    assert_eq!(w.block(flower), Some(AIR));
}

#[test]
fn a_plant_cannot_stand_on_another_plant() {
    let (r, mut w, mut s) = (registry(), world(), Support::new());
    w.set_block(BlockPos::new(0, 8, 0), FLOWER);
    w.set_block(BlockPos::new(0, 9, 0), FLOWER);
    let broke = run(&mut w, &r, &mut s);
    assert_eq!(broke.len(), 1);
    assert_eq!(broke[0].at, BlockPos::new(0, 9, 0));
    assert_eq!(w.block(BlockPos::new(0, 8, 0)), Some(FLOWER));
    w.set_block(BlockPos::new(0, 7, 0), AIR);
    assert_eq!(run(&mut w, &r, &mut s).len(), 1);
    assert_eq!(w.block(BlockPos::new(0, 8, 0)), Some(AIR));
}

#[test]
fn only_a_full_solid_block_supports() {
    let (r, mut w, mut s) = (registry(), world(), Support::new());
    w.set_block(BlockPos::new(1, 8, 1), SLAB);
    w.set_block(BlockPos::new(1, 9, 1), FLOWER);
    assert_eq!(run(&mut w, &r, &mut s).len(), 1, "半砖托不住");
    assert!(can_stand(&w, &r, BlockPos::new(3, 8, 3), FLOWER));
    assert!(
        !can_stand(&w, &r, BlockPos::new(3, 12, 3), FLOWER),
        "下方是空气"
    );
    assert!(
        can_stand(&w, &r, BlockPos::new(3, 12, 3), STONE),
        "整格方块不需要支撑"
    );
    assert!(
        !can_stand(&w, &r, BlockPos::new(1, 9, 1), FLOWER),
        "下方是半砖"
    );
}

#[test]
fn an_unloaded_chunk_below_is_left_alone() {
    let (r, mut w, mut s) = (registry(), World::new(), Support::new());
    w.insert_chunk(ChunkPos::new(0, 1, 0), Chunk::default());
    w.set_block(BlockPos::new(1, 16, 1), FLOWER);
    assert!(run(&mut w, &r, &mut s).is_empty());
    assert_eq!(w.block(BlockPos::new(1, 16, 1)), Some(FLOWER));
}
