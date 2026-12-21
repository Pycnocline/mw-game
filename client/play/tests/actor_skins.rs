#![cfg(feature = "factory")]
//! Hostile mobs get humanoid skins from the default pack's `mob_*` textures.
use mw_play::VoxelGame;
use mw_scene::voxel::{actors::ActorRenderInstance, models::Models, parts_spec::Templates};
use mw_stream::StreamConfig;

fn pack_models() -> Models {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/packs/default/");
    let read = |f: &str| std::fs::read_to_string(format!("{dir}{f}")).unwrap();
    let templates = Templates::parse(&read("models/templates.json")).unwrap();
    let mut models = Models::from_pack(&templates, &read("blocks.json"), &|_| 0).unwrap();
    models.add_icons(&read("models/icons.json")).unwrap();
    models
}

fn instance(kind: &str) -> ActorRenderInstance {
    ActorRenderInstance {
        id: 1,
        kind_name: kind.into(),
        pos: [0.5, 40.0, 0.5],
        yaw: 0.0,
        half_width: 0.35,
        height: 1.8,
    }
}

#[test]
fn walker_and_archer_have_skins_and_passive_actors_stay_boxes() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let game = VoxelGame::open_with(&pack_models(), None, 7, cfg).unwrap();
    let draws = game.actor_draws(&[
        instance("base:mob_wanderer"),
        instance("base:mob_wanderer_ranged"),
        instance("base:wanderer"),
    ]);
    let walker = draws[0].skin.expect("walker skin");
    let archer = draws[1].skin.expect("archer skin");
    assert!(walker.cap.is_some() && archer.cap.is_none());
    assert!(walker.head.iter().chain(&walker.torso).all(|&t| t != 0));
    assert!(archer.head.iter().chain(&archer.torso).all(|&t| t != 0));
    assert_ne!(walker.arm, archer.arm);
    assert!(draws[2].skin.is_none());
}
