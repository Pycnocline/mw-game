#![cfg(feature = "factory")]
use mw_play::VoxelGame;
use mw_scene::voxel::{models::Models, parts_spec::Templates};
use mw_stream::StreamConfig;
use mw_world::{BlockRegistry, Shape};

fn pack_models() -> Models {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/packs/default/");
    let read = |f: &str| std::fs::read_to_string(format!("{dir}{f}")).unwrap();
    let templates = Templates::parse(&read("models/templates.json")).unwrap();
    Models::from_pack(&templates, &read("blocks.json"), &|_| 0).unwrap()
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
