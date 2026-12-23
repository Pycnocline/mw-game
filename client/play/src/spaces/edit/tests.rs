//! 附着空间方块编辑单元测试。

use super::*;
use crate::default_items;
use mw_items::{ItemStack, PlayerInv};
use mw_stream::StreamConfig;

#[test]
fn fill_space_skips_same_block_without_consuming() {
    let dir = std::env::temp_dir().join(format!("mw-fill-space-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open(Some(dir.clone()), 7, cfg).unwrap();
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let stone_item = items.id("stone").unwrap();
    inv.inv.set(0, Some(ItemStack::new(stone_item, 3)));
    let dirt = game.registry().lookup("base:dirt").unwrap();
    let stone = game.registry().lookup("base:stone").unwrap();
    let plan = crate::RingPlan {
        center: [0.5, 400.0, 0.5],
        heading: 0.0,
        lap_seconds: 15.0,
        skin: [dirt, dirt, stone],
    };
    let key = game.spawn_ring(&plan).unwrap();
    let at = BlockPos::new(1, 1, 1);
    game.dim.spaces.spaces.get_mut(key).unwrap().set(at, stone);
    let mut notices = Vec::new();
    let mut survival = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    game.fill_space(
        key,
        at,
        (stone, Hand::Main),
        Some(&mut survival),
        &mut notices,
    );
    assert_eq!(inv.inv.get(0).map(|s| s.count), Some(3));
    assert_eq!(game.dim.spaces.spaces.get(key).unwrap().get(at), stone);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dig_space_with_empty_bag_drops_locally_with_400ms_delay_and_no_overworld_leak() {
    let dir = std::env::temp_dir().join(format!("mw-dig-space-drop-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open(Some(dir.clone()), 7, cfg).unwrap();
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let dirt = game.registry().lookup("base:dirt").unwrap();
    let stone = game.registry().lookup("base:stone").unwrap();
    let dirt_item = items.id("dirt").unwrap();
    let plan = crate::RingPlan {
        center: [0.5, 400.0, 0.5],
        heading: 0.0,
        lap_seconds: 15.0,
        skin: [dirt, dirt, stone],
    };
    let key = game.spawn_ring(&plan).unwrap();
    let at = BlockPos::new(2, 1, 3);
    game.dim.spaces.spaces.get_mut(key).unwrap().set(at, dirt);
    let mut notices = Vec::new();
    {
        let mut survival = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        game.dig_space(
            key,
            at,
            &FrameInput::default(),
            Some(&mut survival),
            &mut notices,
        );
    }
    assert_eq!(game.dim.spaces.spaces.get(key).unwrap().get(at), AIR);
    assert_eq!(
        inv.inv.slots().iter().flatten().count(),
        0,
        "空包也不直接进背包"
    );
    let overworld = mw_mod_drops::DropLocation::overworld();
    let loc = mw_mod_drops::DropLocation::in_space(mw_mod_drops::DEFAULT_DIM, key.0);
    assert_eq!(game.loose_items_in(&overworld).count(), 0, "不得漏到主世界");
    let local: Vec<_> = game.loose_items_in(&loc).collect();
    assert_eq!(local.len(), 1);
    assert_eq!((local[0].item, local[0].count), (dirt_item.0, 1));
    assert_eq!(local[0].pos, [2.5, 1.5, 3.5]);
    assert!(local[0].delay > 0.35 && local[0].delay <= 0.4 + 1e-4);

    // 400 ms 延迟期内不可拾取。
    let mut survival = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    assert!(game
        .collect_in_space(key, [2.5, 1.5, 3.5], 0.05, &mut survival)
        .is_empty());
    let env = mw_mod_drops::DropEnv::vacuum(mw_mod_drops::FrameSample::stationary(0, [0.0; 3]));
    for _ in 0..30 {
        game.step_space_drops(key, &env, 1.0 / 60.0);
    }
    let pos = game.loose_items_in(&loc).next().unwrap().pos;
    let mut survival = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    assert_eq!(
        game.collect_in_space(key, pos, 0.05, &mut survival),
        vec![(dirt_item.0, 1)]
    );
    assert_eq!(game.loose_items_in(&loc).count(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}
