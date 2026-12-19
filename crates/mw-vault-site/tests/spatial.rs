use mw_vault::register_vault_blocks;
use mw_vault_site::{edge_of, Capsule, SpatialError};
use mw_world::{
    BlockAccess, BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR,
};

struct Rig {
    world: World,
    reg: Registry,
}

fn rig() -> Rig {
    let mut reg = Registry::new();
    let mut stone = BlockDef::solid("base:stone", 1);
    stone.textures = [1; 6];
    reg.register(stone).unwrap();
    register_vault_blocks(&mut reg).unwrap();
    let mut world = World::new();
    for x in -1..=2 {
        for y in -1..=2 {
            for z in -1..=2 {
                world.insert_chunk(ChunkPos::new(x, y, z), Chunk::default());
            }
        }
    }
    Rig { world, reg }
}

fn id(r: &Rig, n: &str) -> mw_world::BlockId {
    r.reg.lookup(n).unwrap()
}

#[test]
fn tiers_give_the_documented_edges() {
    assert_eq!(
        (edge_of(1), edge_of(2), edge_of(3)),
        (Some(4), Some(10), Some(24))
    );
    assert_eq!((edge_of(0), edge_of(4)), (None, None));
}

#[test]
fn sealing_clears_the_world_and_unsealing_restores_it_elsewhere() {
    let mut r = rig();
    let (stone, lamp) = (id(&r, "base:stone"), id(&r, "base:vault_crystal_lamp"));
    let o = BlockPos::new(2, 2, 2);
    r.world.set_block(o, stone);
    r.world.set_block(o.offset([3, 3, 3]), lamp);
    r.world.set_block(o.offset([1, 0, 2]), stone);
    let cap = Capsule::seal(&mut r.world, &r.reg, o, 1, &|_| false).unwrap();
    assert_eq!((cap.edge, cap.blocks()), (4, 3));
    assert_eq!(r.world.block(o), Some(AIR), "sealed blocks leave the world");
    let far = BlockPos::new(20, 5, 20);
    assert_eq!(cap.unseal(&mut r.world, &r.reg, far), Ok(0));
    assert_eq!(r.world.block(far), Some(stone));
    assert_eq!(r.world.block(far.offset([3, 3, 3])), Some(lamp));
    assert_eq!(r.world.block(far.offset([1, 0, 2])), Some(stone));
    assert_eq!(r.world.block(far.offset([1, 1, 1])), Some(AIR));
}

#[test]
fn a_refusal_changes_nothing_and_names_the_cell() {
    let mut r = rig();
    let (stone, rack) = (id(&r, "base:stone"), id(&r, "base:vault_rack"));
    let o = BlockPos::new(2, 2, 2);
    r.world.set_block(o, stone);
    r.world.set_block(o.offset([2, 2, 2]), rack);
    let forbid = move |b| b == rack;
    assert_eq!(
        Capsule::seal(&mut r.world, &r.reg, o, 1, &forbid),
        Err(SpatialError::Forbidden(o.offset([2, 2, 2])))
    );
    assert_eq!(r.world.block(o), Some(stone), "nothing was taken");
    assert_eq!(
        Capsule::seal(&mut r.world, &r.reg, BlockPos::new(-3, -3, -3), 1, &|_| {
            false
        }),
        Err(SpatialError::Empty)
    );
    assert_eq!(
        Capsule::seal(&mut r.world, &r.reg, BlockPos::new(500, 0, 0), 1, &|_| {
            false
        }),
        Err(SpatialError::NotLoaded(BlockPos::new(500, 0, 0)))
    );
    assert_eq!(
        Capsule::seal(&mut r.world, &r.reg, o, 9, &|_| false),
        Err(SpatialError::NoSuchTier)
    );
}

#[test]
fn unsealing_into_a_taken_cell_places_nothing() {
    let mut r = rig();
    let stone = id(&r, "base:stone");
    let o = BlockPos::new(2, 2, 2);
    r.world.set_block(o, stone);
    r.world.set_block(o.offset([1, 1, 1]), stone);
    let cap = Capsule::seal(&mut r.world, &r.reg, o, 1, &|_| false).unwrap();
    let there = BlockPos::new(20, 5, 20);
    r.world.set_block(there.offset([1, 1, 1]), stone);
    assert_eq!(
        cap.unseal(&mut r.world, &r.reg, there),
        Err(SpatialError::Occupied(there.offset([1, 1, 1])))
    );
    assert_eq!(r.world.block(there), Some(AIR), "no partial placement");
}

#[test]
fn bytes_round_trip_and_garbage_is_rejected() {
    let mut r = rig();
    let stone = id(&r, "base:stone");
    let o = BlockPos::new(2, 2, 2);
    for d in [[0, 0, 0], [3, 3, 3], [1, 2, 3]] {
        r.world.set_block(o.offset(d), stone);
    }
    let cap = Capsule::seal(&mut r.world, &r.reg, o, 1, &|_| false).unwrap();
    let bytes = cap.to_bytes();
    assert!(bytes.len() < 100, "runs keep a mostly empty region small");
    assert_eq!(Capsule::from_bytes(&bytes), Ok(cap));
    assert!(Capsule::from_bytes(&bytes[..bytes.len() - 2]).is_err());
    assert!(Capsule::from_bytes(&[9, 4]).is_err());
}

#[test]
fn unknown_names_are_skipped_when_unsealing() {
    let mut r = rig();
    let stone = id(&r, "base:stone");
    r.world.set_block(BlockPos::new(2, 2, 2), stone);
    let mut cap =
        Capsule::seal(&mut r.world, &r.reg, BlockPos::new(2, 2, 2), 1, &|_| false).unwrap();
    cap.names[0] = "base:removed_block".into();
    assert_eq!(
        cap.unseal(&mut r.world, &r.reg, BlockPos::new(20, 5, 20)),
        Ok(1)
    );
}
