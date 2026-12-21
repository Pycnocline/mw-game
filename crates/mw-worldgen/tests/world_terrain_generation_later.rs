//! 地形生成后期内容组玩法验收：读分片，驱动 `world_terrain_generation_later`。期望值按 Issue 说明列手工推导。

use mw_worldgen::world_terrain_generation_later::*;
use std::collections::BTreeSet;

fn shard_path(name: &str) -> String {
    format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn ids(text: &str) -> BTreeSet<String> {
    text.split("\"id\": \"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].to_owned())
        .collect()
}

fn plan(text: &str, group: &str) -> BTreeSet<String> {
    let rest = &text[text.find(&format!("\"{group}\": [")).unwrap()..];
    let body = &rest[rest.find('[').unwrap() + 1..];
    body[..body.find(']').unwrap()]
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

#[test]
fn shard_ids_equal_plan() {
    let s = std::fs::read_to_string(shard_path(
        "shards/world-terrain-generation-later/shard.json",
    ))
    .unwrap();
    let p = std::fs::read_to_string(shard_path("shard-plan.json")).unwrap();
    assert_eq!(ids(&s), plan(&p, "world-terrain-generation-later"));
    assert_eq!(ids(&s).len(), 19);
}

#[test]
fn saw_tiers_cut_shallow_mid_deep() {
    use DepthBand::*;
    assert!(saw_can_cut(1, Shallow) && !saw_can_cut(1, Mid));
    assert!(saw_can_cut(2, Mid) && !saw_can_cut(2, Deep));
    assert!(saw_can_cut(3, Deep) && saw_can_cut(3, Shallow));
    assert!(!saw_can_cut(0, Shallow));
    assert_eq!(
        saw_drop(2, Mid, "base:stone").as_deref(),
        Some("base:stone")
    );
    assert_eq!(saw_drop(1, Deep, "base:stone"), None);
}

#[test]
fn mud_slows_without_hurting_and_gives_clay() {
    assert_eq!(mud_speed(1000), 600);
    assert_eq!(mud_speed(5), 3);
    const _: () = assert!(!MUD_HURTS && !MUD_TRAPS);
    assert_eq!(MUD_DROP, "base:clay");
    assert!(mud_allowed(true, true) && !mud_allowed(true, false) && !mud_allowed(false, true));
}

#[test]
fn caves_and_cliffs() {
    assert_eq!(cave_column(true), "base:stalagmite");
    assert_eq!(cave_column(false), "base:stalactite");
    assert!(column_pairs(4, 4) && !column_pairs(4, 3));
    assert!(crag_allowed(true) && !crag_allowed(false));
    assert_eq!(CRAG_DROP, "base:stone");
}

#[test]
fn flora_follows_water_depth_and_forest() {
    let shore = Site {
        water_depth: 0,
        shore: true,
        mature_forest: false,
    };
    let shallow = Site {
        water_depth: 1,
        shore: false,
        mature_forest: false,
    };
    let deep = Site {
        water_depth: 5,
        shore: false,
        mature_forest: false,
    };
    let wood = Site {
        water_depth: 0,
        shore: false,
        mature_forest: true,
    };
    assert!(cattail_ok(&shore) && cattail_ok(&shallow) && !cattail_ok(&deep));
    assert!(kelp_ok(&deep) && !kelp_ok(&shallow));
    assert!(leaf_pile_ok(&wood) && !leaf_pile_ok(&shore));
    assert!(water_lily_ok(&shallow) && !water_lily_ok(&deep));
    assert!(water_weed_ok(&shallow) && !water_weed_ok(&deep));
}

#[test]
fn landmarks_glow_and_banded_rock() {
    assert!(
        landmark_allowed(true, false)
            && landmark_allowed(false, true)
            && !landmark_allowed(false, false)
    );
    assert!(!landmark_breakable(Landmark::Arch));
    assert_eq!(glow_level("base:cave_crystal"), Some(6));
    assert_eq!(glow_level("base:stone"), None);
    assert!(glow_harvestable("base:glow_mushroom") && !glow_harvestable("base:cave_moss"));
    assert!(banded_ok(DepthBand::Mid) && !banded_ok(DepthBand::Deep));
}
