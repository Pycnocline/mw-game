//! 开合规则接线：用最小的方块表与世界验证状态切换。

use mw_mod_blocks::{open_blocks, toggle, Outcome, UseCtx, OPENABLES};
use mw_world::{
    BlockAccess, BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR,
};

fn fixture() -> (Registry, World) {
    let mut reg = Registry::new();
    for o in OPENABLES {
        reg.register(BlockDef::solid(&format!("base:{}", o.key), 1))
            .unwrap();
    }
    for n in open_blocks() {
        reg.register(BlockDef::solid(&n, 1)).unwrap();
    }
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    (reg, world)
}

fn put(world: &mut World, reg: &Registry, name: &str) -> (BlockPos, BlockId) {
    let at = BlockPos::new(1, 1, 1);
    let id = reg.lookup(name).unwrap();
    world.set_block_with(at, id, reg);
    (at, id)
}

#[test]
fn wooden_door_opens_by_hand_and_closes_again() {
    let (reg, mut world) = fixture();
    let (at, _) = put(&mut world, &reg, "base:door_wood");
    let ctx = UseCtx::default();
    assert_eq!(toggle(&mut world, &reg, at, ctx), Outcome::Opened);
    assert_eq!(world.block(at), reg.lookup("base:door_wood_open"));
    assert_eq!(toggle(&mut world, &reg, at, ctx), Outcome::Closed);
    assert_eq!(world.block(at), reg.lookup("base:door_wood"));
}

#[test]
fn cleanroom_door_opens_by_hand() {
    let (reg, mut world) = fixture();
    let (at, closed) = put(&mut world, &reg, "base:cleanroom_door");
    let ctx = UseCtx::default();
    assert_eq!(toggle(&mut world, &reg, at, ctx), Outcome::Opened);
    assert_eq!(world.block(at), reg.lookup("base:cleanroom_door_open"));
    assert_eq!(toggle(&mut world, &reg, at, ctx), Outcome::Closed);
    assert_eq!(world.block(at), Some(closed));
}

#[test]
fn steel_door_needs_key_or_signal() {
    let (reg, mut world) = fixture();
    let (at, closed) = put(&mut world, &reg, "base:door_steel");
    assert_eq!(
        toggle(&mut world, &reg, at, UseCtx::default()),
        Outcome::NeedKey
    );
    assert_eq!(world.block(at), Some(closed));
    let key = UseCtx {
        has_key: true,
        ..UseCtx::default()
    };
    assert_eq!(toggle(&mut world, &reg, at, key), Outcome::Opened);
}

#[test]
fn sliding_door_refuses_to_close_on_an_occupant() {
    let (reg, mut world) = fixture();
    let (at, _) = put(&mut world, &reg, "base:door_sliding");
    assert_eq!(
        toggle(&mut world, &reg, at, UseCtx::default()),
        Outcome::Opened
    );
    let busy = UseCtx {
        inside: 1,
        ..UseCtx::default()
    };
    assert_eq!(toggle(&mut world, &reg, at, busy), Outcome::Blocked);
    assert_eq!(world.block(at), reg.lookup("base:door_sliding_open"));
    assert_eq!(
        toggle(&mut world, &reg, at, UseCtx::default()),
        Outcome::Closed
    );
}

#[test]
fn plain_blocks_are_not_openable() {
    let (reg, mut world) = fixture();
    let at = BlockPos::new(1, 1, 1);
    assert_eq!(
        toggle(&mut world, &reg, at, UseCtx::default()),
        Outcome::NotOpenable
    );
}

#[test]
fn only_open_panels_and_thin_parts_let_a_body_through() {
    use mw_mod_blocks::{interactive, passable};
    for name in [
        "base:door_wood_open",
        "base:curtain",
        "base:desk_bell",
        "base:lift_pad",
    ] {
        assert!(passable(name), "{name}");
    }
    for name in ["base:door_wood", "base:stone", "base:vault_wall_cracked"] {
        assert!(!passable(name), "{name}");
    }
    assert!(interactive("base:vault_wire_tee_r3") && interactive("base:vault_floor_cracked"));
    assert!(!interactive("base:vault_lamp") && !interactive("base:stone"));
}
