//! 光照没算完的区块，单格读数用直射天光估值；算完后与正式光照一致。

use mw_world::*;

const STONE: BlockId = BlockId(1);
const MURK: BlockId = BlockId(2);

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    let murk = BlockDef {
        opaque: false,
        light_filter: 2,
        ..BlockDef::solid("base:murk", 2)
    };
    r.register(murk).unwrap();
    r
}

/// 一个还没算过光照的区块：底层铺石头，(1, 8, 1) 有石顶，(2, 8, 2) 有滤光方块。
fn unlit() -> World {
    let mut chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(BlockPos::new(x, 0, z).local(), STONE);
        }
    }
    chunk.set(BlockPos::new(1, 8, 1).local(), STONE);
    chunk.set(BlockPos::new(2, 8, 2).local(), MURK);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), chunk);
    world
}

#[test]
fn unlit_chunk_reads_direct_sky_instead_of_black() {
    let (world, reg) = (unlit(), registry());
    let open = BlockPos::new(5, 1, 5);
    assert_eq!(world.light(open).sky, 0);
    assert_eq!(world.light_or_sky(open, &reg).sky, 15);
    assert_eq!(world.light_or_sky(open, &reg).block, 0);
    // 石顶下面没有直射天光；滤光方块下面按过滤和衰减扣减。
    assert_eq!(world.light_or_sky(BlockPos::new(1, 1, 1), &reg).sky, 0);
    assert_eq!(world.light_or_sky(BlockPos::new(2, 7, 2), &reg).sky, 12);
    assert_eq!(world.light_or_sky(BlockPos::new(2, 5, 2), &reg).sky, 10);
    // 没装入的地方按开阔天空。
    assert_eq!(world.light_or_sky(BlockPos::new(100, 1, 100), &reg).sky, 15);
}

#[test]
fn settled_chunk_reads_the_computed_light() {
    let (mut world, reg) = (unlit(), registry());
    let pos = ChunkPos::new(0, 0, 0);
    let region = compute_region(&world, &reg, pos);
    apply_region(&mut world, pos, region);
    assert!(world.light_settled(pos));
    for at in [(5, 1, 5), (1, 1, 1), (2, 5, 2)] {
        let at = BlockPos::new(at.0, at.1, at.2);
        assert_eq!(world.light_or_sky(at, &reg), world.light(at));
    }
}
