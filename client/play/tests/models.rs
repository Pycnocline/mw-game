#![cfg(feature = "factory")]
use mw_play::VoxelGame;
use mw_scene::voxel::{models::Models, parts_spec::Templates};
use mw_stream::StreamConfig;
use mw_world::{BlockRegistry, Shape};

fn pack_models() -> Models {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/packs/default/");
    let read = |f: &str| std::fs::read_to_string(format!("{dir}{f}")).unwrap();
    let templates = Templates::parse(&read("models/templates.json")).unwrap();
    Models::from_pack(&templates, &read("blocks.json"), &mw_play::conduit_group).unwrap()
}

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

#[test]
fn machine_and_cable_blocks_take_their_pack_shapes_and_textures() {
    let models = pack_models();
    let game = VoxelGame::open_with(&models, None, 7, cfg()).unwrap();
    let reg = game.registry();
    for name in ["base:press", "base:cable_t3"] {
        let def = reg.def(reg.lookup(name).unwrap()).unwrap();
        assert!(matches!(def.shape, Shape::Parts(_)), "{name}");
    }
    // Every model texture has a resident slot, and none is the missing tile.
    let names = game.tile_names();
    assert!(!names.is_empty());
    assert!(names.iter().all(|(slot, _)| *slot != 0));
}

#[test]
fn without_models_blocks_stay_full_cubes() {
    let game = VoxelGame::open(None, 7, cfg()).unwrap();
    let reg = game.registry();
    let def = reg.def(reg.lookup("base:press").unwrap()).unwrap();
    assert!(matches!(def.shape, Shape::Full));
}

/// 栅栏朝东边的方块伸不伸横杆。
fn fence_reaches(name: &str, neighbor: &str) -> bool {
    use mw_world::{connection_mask, BlockPos, Chunk, Face, World};
    let game = VoxelGame::open_with(&pack_models(), None, 7, cfg()).unwrap();
    let reg = game.registry();
    let mut world = World::new();
    let pos = BlockPos::new(4, 4, 4);
    world.insert_chunk(pos.chunk(), Chunk::default());
    world.set_block(pos, reg.lookup(name).unwrap());
    world.set_block(pos.neighbor(Face::PosX), reg.lookup(neighbor).unwrap());
    let east = Face::ALL.iter().position(|f| *f == Face::PosX).unwrap();
    connection_mask(&world, reg, pos) == 1 << east
}

#[test]
fn fences_join_fences_gates_and_walls_but_not_loose_shapes() {
    for joined in [
        "base:fence_wood",
        "base:fence_steel",
        "base:fence_gate_wood",
        "base:stone",
    ] {
        assert!(fence_reaches("base:fence_wood", joined), "{joined}");
    }
    for apart in ["base:torch_floor", "base:cable_t3", "base:press"] {
        assert!(!fence_reaches("base:fence_wood", apart), "{apart}");
    }
}

#[test]
fn fence_rails_block_the_gap_between_posts() {
    let game = VoxelGame::open_with(&pack_models(), None, 7, cfg()).unwrap();
    let reg = game.registry();
    let boxes = reg.collision_boxes(reg.lookup("base:fence_wood").unwrap());
    for edge in [0, 2] {
        assert!(boxes.iter().any(|b| b.min[edge] == 0));
        assert!(boxes.iter().any(|b| b.max[edge] == mw_world::UNITS));
    }
    // 没有朝上下伸的臂。
    let Shape::Parts(shape) = &reg
        .def(reg.lookup("base:fence_wood").unwrap())
        .unwrap()
        .shape
    else {
        panic!("栅栏没有模型");
    };
    let arms = shape.arms().unwrap();
    assert_eq!(arms.boxes.iter().filter(|b| !b.is_empty()).count(), 4);
}

#[test]
fn flowers_with_petals_sway_as_a_whole() {
    let mut models = pack_models();
    let blocks = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/packs/default/blocks.json"
    );
    models
        .add_finishes(&std::fs::read_to_string(blocks).unwrap())
        .unwrap();
    let game = VoxelGame::open_with(&models, None, 7, cfg()).unwrap();
    let reg = game.registry();
    for name in ["base:flower_red", "base:flower_red"] {
        let def = reg.def(reg.lookup(name).unwrap()).unwrap();
        assert!(def.finish.petals.is_some() && def.waving, "{name}");
    }
}
