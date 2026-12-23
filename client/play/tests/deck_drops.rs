//! 客户端掉落物集成测试：满背包舱内挖掘留舱、空间隔离与合并、空包普通世界平台落地。

use mw_items::{ItemStack, PlayerInv};
use mw_mod_drops::{DropEnv, DropLocation, FrameSample, DEFAULT_DIM};
use mw_play::{default_items, Mode, RingPlan, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn total(p: &PlayerInv) -> u32 {
    p.inv.slots().iter().flatten().map(|s| s.count).sum()
}

#[test]
fn space_drops_stay_isolated_and_merge_when_placed_together() {
    let (items, _) = default_items().unwrap();
    let mut game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let dirt = items.id("dirt").unwrap();
    let stone = game.registry().lookup("base:stone").unwrap();

    let s1_key = game
        .spawn_ring(&RingPlan {
            center: [0.5, 400.0, 0.5],
            heading: 0.0,
            lap_seconds: 120.0,
            skin: [stone; 3],
        })
        .unwrap();
    game.set_ring_vacuum(s1_key, true).unwrap();
    let s2_key = game
        .spawn_ring(&RingPlan {
            center: [500.5, 400.0, 500.5],
            heading: 0.0,
            lap_seconds: 120.0,
            skin: [stone; 3],
        })
        .unwrap();
    game.set_ring_vacuum(s2_key, true).unwrap();
    assert_ne!(s1_key, s2_key);

    let loc1 = DropLocation::in_space(DEFAULT_DIM, s1_key.0);
    let loc2 = DropLocation::in_space(DEFAULT_DIM, s2_key.0);
    let overworld = DropLocation::overworld();

    // 在两个相距很远的空间的相同局部坐标分别放置 3 件和 4 件同类物品。
    game.drop_item_in(
        loc1.clone(),
        [0.5, 1.0, 0.5],
        ItemStack::new(dirt, 3),
        64,
        0.0,
    );
    game.drop_item_in(
        loc2.clone(),
        [0.5, 1.0, 0.5],
        ItemStack::new(dirt, 4),
        64,
        0.0,
    );

    let env = DropEnv::vacuum(FrameSample::stationary(0, [0.0; 3]));
    game.step_space_drops(s1_key, &env, 1.0 / 120.0);
    game.step_space_drops(s2_key, &env, 1.0 / 120.0);

    assert_eq!(game.loose_items_in(&overworld).count(), 0);
    assert_eq!(game.loose_items_in(&loc1).map(|d| d.count).sum::<u32>(), 3);
    assert_eq!(game.loose_items_in(&loc2).map(|d| d.count).sum::<u32>(), 4);

    // 玩家在空间 1 拾取只会拿到空间 1 的 3 件，不会串拾取空间 2 的 4 件。
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let picked = game.collect_in_space(s1_key, [0.5, 1.0, 0.5], 0.05, &mut s);
    assert_eq!(picked, vec![(dirt.0, 3)]);
    assert_eq!(game.loose_items_in(&loc1).count(), 0);
    assert_eq!(game.loose_items_in(&loc2).map(|d| d.count).sum::<u32>(), 4);

    // 放回同一空间并靠近时合并为 7 件。
    game.drop_item_in(
        loc2.clone(),
        [0.5, 1.0, 0.5],
        ItemStack::new(dirt, 3),
        64,
        0.0,
    );
    game.step_space_drops(s2_key, &env, 1.0 / 120.0);
    let counts: Vec<u32> = game.loose_items_in(&loc2).map(|d| d.count).collect();
    assert_eq!(counts, vec![7]);
}

#[test]
fn full_inventory_dig_on_ring_keeps_drop_in_cabin_until_space_freed() {
    let (items, _) = default_items().unwrap();
    let mut game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let stone = game.registry().lookup("base:stone").unwrap();
    // 标准大环内半径约 645.9 格，环心须抬高至高空避免内甲板穿进主世界岩层。
    let key = game
        .spawn_ring(&RingPlan {
            center: [0.5, 1000.0, 0.5],
            heading: 0.0,
            lap_seconds: 10.0,
            skin: [stone; 3],
        })
        .unwrap();
    game.set_ring_vacuum(key, true).unwrap();

    // #2535 起进入环面体积不再自动吸附到甲板或授予站立，须共转放到内甲板入口。
    game.return_to_ring_entrance(key).unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let pick = items.id("iron_pick").unwrap();
    for i in 0..inv.inv.len() {
        inv.inv.set(i, Some(ItemStack::new(pick, 1)));
    }
    let full_before = total(&inv);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    for _ in 0..30 {
        game.frame_with(&FrameInput::default(), 1.0 / 60.0, &mut s);
    }
    let (on, feet) = game.on_space().expect("应位于大环内甲板");
    assert_eq!(on, key);
    assert!(
        feet.y.abs() < 0.01 && game.player().body.on_ground,
        "挖掘前必须稳站在内甲板上: feet={feet}"
    );
    let below = BlockPos::new(feet.x.floor() as i32, -1, feet.z.floor() as i32);
    assert_eq!(
        game.space_block(key, below),
        Some(stone),
        "脚下方块应为待挖掘的石头"
    );
    let look_down = FrameInput {
        mouse_delta: glam::Vec2::new(0.0, 1e5),
        ..FrameInput::default()
    };
    game.frame_with(&look_down, 1.0 / 60.0, &mut s);
    let dig = FrameInput {
        attack_held: true,
        ..FrameInput::default()
    };
    for _ in 0..600 {
        game.frame_with(&dig, 1.0 / 60.0, &mut s);
        if game.loose_items().count() > 0 {
            break;
        }
    }
    assert_eq!(
        game.space_block(key, below),
        Some(AIR),
        "脚下方块必须被挖掉"
    );

    let loc = DropLocation::in_space(DEFAULT_DIM, key.0);
    assert_eq!(total(s.inv), full_before, "满背包挖掘不塞入背包");
    let in_cabin: Vec<_> = game
        .loose_items_in(&loc)
        .map(|d| (d.id, d.pos, d.count))
        .collect();
    assert!(!in_cabin.is_empty(), "满背包挖掘产物必须留在舱内");
    assert_eq!(
        game.loose_items_in(&DropLocation::overworld()).count(),
        0,
        "不得退回主世界"
    );

    // 腾出背包空位并等冷却过后，可一次性从舱内取回。
    s.inv.inv.set(0, None);
    let env = DropEnv::vacuum(FrameSample::stationary(0, [0.0; 3]));
    for _ in 0..60 {
        game.step_space_drops(key, &env, 1.0 / 60.0);
    }
    let target_pos = game.loose_items_in(&loc).next().unwrap().pos;
    let picked = game.collect_in_space(key, target_pos, 0.05, &mut s);
    assert!(!picked.is_empty(), "腾出空位后应能取回舱内掉落");
    assert_eq!(
        game.loose_items_in(&loc).count(),
        0,
        "取回后舱内不应残留副本"
    );
}
