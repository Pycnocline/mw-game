//! 用分区走真实单机背包与工厂路径，包括坏盘整盘拒绝、跨读档载入。

use super::*;
use crate::ctx::hover;
use mw_items::{ItemStack, PlayerInv};
use mw_play::{Mode, Survival, WorldProfile, PROGRAM_KEY};
use mw_stream::StreamConfig;
use mw_worldgen::FLAT_PRESET;
use std::path::Path;

fn open(dir: Option<&Path>) -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with_preset(
        &Default::default(),
        dir.map(Path::to_path_buf),
        3,
        cfg,
        WorldProfile::stable(),
        Default::default(),
        FLAT_PRESET,
    )
    .unwrap();
    hover(&mut game);
    game
}

#[test]
fn disk_showcase_keeps_both_programs_after_reopening() {
    let dir = std::env::temp_dir().join(format!("mw-disk-showcase-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let mut game = open(Some(&dir));
    disk::build(&mut game).unwrap();
    game.save().unwrap();
    drop(game);
    let mut game = open(Some(&dir));
    disk::verify(&mut game).unwrap();
    drop(game);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn plain_pipe_settings_cannot_load_a_program_even_when_it_is_valid() {
    let mut game = open(None);
    let pos = side(3, 5);
    goto(&mut game, pos).unwrap();
    let node = game.registry().lookup("base:route_node").unwrap();
    put(&mut game, pos, node).unwrap();
    settle(&mut game, 5);
    game.configure_pipe(pos, "route:add:desk").unwrap();
    for spec in [
        "mw-route-program 1\nroute:kits:0\nroute:add:sweep",
        "base:mw-route-program 1\nroute:kits:0\nroute:add:sweep",
    ] {
        assert!(game.configure_pipe(pos, spec).is_err());
        assert_eq!(game.pipe_config(pos), ["route:kits:0", "route:add:desk"]);
    }
}

#[test]
fn disk_rejects_bad_programs_and_unsplittable_stacks_without_partial_writes() {
    let mut game = open(None);
    let pos = side(1, 5);
    goto(&mut game, pos).unwrap();
    let node = game.registry().lookup("base:route_node").unwrap();
    put(&mut game, pos, node).unwrap();
    settle(&mut game, 5);
    game.configure_pipe(pos, "route:add:desk").unwrap();
    game.configure_pipe(pos, "route:order:iron_dust:7").unwrap();
    let items = game.shared_catalog().0;
    let disk = ItemStack::new(items.id("dispatch_disk").unwrap(), 1);
    let mut inv = PlayerInv::new();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    for line in [
        "route:order:iron_dust:2",
        "route:add:maintain:unknown:1",
        "route:kits:3",
        "route:add:extract:3:*",
        "route:add:sweep\nroute:add:sweep",
    ] {
        let bytes = format!("mw-route-program 1\nroute:add:desk\n{line}").into_bytes();
        s.inv
            .inv
            .set(0, Some(items.with_entry(disk, PROGRAM_KEY, Some(bytes))));
        assert!(game.configure_held(&mut s, pos, "disk:load").is_err());
        assert_eq!(
            game.pipe_config(pos),
            ["route:kits:0", "route:add:desk", "route:order:iron_dust:7"]
        );
    }
    let node_item = items.id("route_node").unwrap();
    for i in 1..s.inv.inv.len() {
        s.inv.inv.set(i, Some(ItemStack::new(node_item, 64)));
    }
    let tagged = items.with_entry(disk, "name", Some(b"D".to_vec()));
    s.inv.inv.set(0, Some(tagged.with_count(2)));
    let before = s.inv.clone();
    assert!(game.configure_held(&mut s, pos, "disk:write").is_err());
    assert_eq!(*s.inv, before);
    s.inv.inv.set(0, Some(tagged));
    game.configure_held(&mut s, pos, "disk:write").unwrap();
    let saved = mw_items::save::player_to_json(&items, s.inv);
    let loaded = mw_items::save::player_from_json(&items, &saved).unwrap();
    let held = loaded.held().unwrap();
    assert_eq!(items.entry(held, "name").unwrap(), b"D");
    assert_eq!(
        items.entry(held, PROGRAM_KEY).unwrap(),
        b"mw-route-program 1\nroute:kits:0\nroute:add:desk"
    );
}

#[test]
fn handheld_orderer_reaches_the_same_desk_after_reopening() {
    let dir = std::env::temp_dir().join(format!("mw-remote-showcase-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let mut game = open(Some(&dir));
    remote::build(&mut game).unwrap();
    game.save().unwrap();
    drop(game);
    let mut game = open(Some(&dir));
    remote::verify(&mut game).unwrap();
    drop(game);
    std::fs::remove_dir_all(dir).unwrap();
}
