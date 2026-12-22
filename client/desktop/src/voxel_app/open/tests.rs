//! 用真实建档和继续入口验证玩法包恢复、物品表共享和缺包时的玩家数据保护。
//! 旧侧车导入见 `import_tests`。

use super::open_game;
use crate::voxel_ui::VoxelUi;
use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_play::{ThreadBudget, VoxelGame, WorldProfile};
use mw_stream::StreamConfig;
use mw_ui::PackSelection;
use std::path::{Path, PathBuf};

pub(super) fn temp_dir(tag: &str) -> PathBuf {
    let instant = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "mw-desktop-packs-{tag}-{instant}-{}",
        std::process::id()
    ))
}

pub(super) fn open(dir: &Path, packs: Option<PackSelection>) -> VoxelGame {
    let view = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 1,
        ..Default::default()
    };
    let budget = ThreadBudget {
        sim: 1,
        chunks: 1,
        reserved: 1,
    };
    open_game(
        &Default::default(),
        Some(dir.into()),
        2026,
        view,
        WorldProfile::stable(),
        packs,
        budget,
        None,
    )
    .unwrap()
}

fn round_trip(selected: PackSelection, key: &str) {
    let dir = temp_dir(key);
    {
        let mut game = open(&dir, Some(selected));
        let mut vui = VoxelUi::in_world(&game).unwrap();
        let items = game.items();
        assert!(std::ptr::eq(items, vui.ui.items()));
        assert!(items.id("press").is_none());
        let stack = ItemStack::new(items.id(key).unwrap(), 3);
        let named = items.with_entry(stack, "test.name", Some(vec![3, 2, 1]));
        vui.ui.player_mut().inv.set(0, Some(named));
        vui.stage(&mut game);
        game.save().unwrap();
    }
    {
        let game = open(&dir, None);
        let mut vui = VoxelUi::in_world(&game).unwrap();
        assert!(vui.take_notices().is_empty());
        let items = game.items();
        assert!(std::ptr::eq(items, vui.ui.items()));
        assert!(items.id("press").is_none());
        assert_eq!(items.id("seed_wheat").is_some(), selected.farm);
        let stack = vui.ui.player().inv.get(0).unwrap();
        assert_eq!(items.get(stack.item).key, key);
        assert_eq!(stack.count, 3);
        assert_eq!(items.entry(stack, "test.name"), Some(vec![3, 2, 1]));
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn sandbox_restores_player_items_with_the_world_catalog() {
    round_trip(PackSelection::sandbox_only(), "log");
}

#[cfg(feature = "farm")]
#[test]
fn farm_without_factory_restores_player_items_with_the_world_catalog() {
    round_trip(
        PackSelection {
            farm: true,
            ..PackSelection::sandbox_only()
        },
        "seed_wheat",
    );
}

#[test]
fn unavailable_items_stop_open_without_quarantining_a_valid_inventory() {
    let dir = temp_dir("missing");
    let mut game = open(&dir, Some(PackSelection::sandbox_only()));
    game.save().unwrap();
    let items = ItemRegistry::from_json(
        r#"{"items":[{"key":"foreign_seed","name":"Seed","category":"material"}]}"#,
    )
    .unwrap();
    let mut inv = PlayerInv::new();
    inv.off.set(
        0,
        Some(ItemStack::new(items.id("foreign_seed").unwrap(), 1)),
    );
    let saved = mw_items::save::player_to_json(&items, &inv);
    assert!(mw_items::save::player_from_json(&items, &saved).is_ok());
    let ui = VoxelUi::new(&game).unwrap();
    drop(game);
    for mode in ["survival", "creative"] {
        let mut data: serde_json::Value = serde_json::from_str(&ui.ui.snapshot()).unwrap();
        data[mode] = saved.clone().into();
        let text = data.to_string();
        let path = dir.join("player.json");
        std::fs::write(&path, &text).unwrap();
        let game = open(&dir, None);
        let Err(error) = VoxelUi::in_world(&game) else {
            panic!("missing pack item accepted")
        };
        assert!(error.contains("foreign_seed"), "{error}");
        assert_eq!(std::fs::read_to_string(path).unwrap(), text);
        assert!(!dir.join("player.json.corrupt").exists());
    }
    std::fs::remove_dir_all(dir).unwrap();
}

mod import_tests;
mod waypoint_tests;
