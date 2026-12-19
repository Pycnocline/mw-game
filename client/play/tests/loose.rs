//! 世界里的掉落物：挖方块、丢出、存档。

use glam::Vec2;
use mw_items::{ItemStack, PlayerInv};
use mw_play::default_items;
use mw_play::{Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use std::path::PathBuf;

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

fn settle(game: &mut VoxelGame, s: &mut Survival) {
    for _ in 0..300 {
        game.frame_with(&FrameInput::default(), 0.016, s);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn dig_down(game: &mut VoxelGame, s: &mut Survival, secs: f32) {
    let look = FrameInput {
        mouse_delta: Vec2::new(0., 4000.),
        ..FrameInput::default()
    };
    game.frame_with(&look, 0.016, s);
    let attack = FrameInput {
        attack_held: true,
        ..FrameInput::default()
    };
    for _ in 0..(secs / 0.05) as usize {
        game.frame_with(&attack, 0.05, s);
    }
}

#[test]
fn a_full_backpack_still_digs_and_the_drop_stays_on_the_ground() {
    let (items, _) = default_items().unwrap();
    let mut game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let pick = items.id("iron_pick").unwrap();
    for i in 0..inv.inv.len() {
        inv.inv.set(i, Some(ItemStack::new(pick, 1)));
    }
    let before = total(&inv);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    settle(&mut game, &mut s);
    dig_down(&mut game, &mut s, 3.0);
    assert_eq!(total(s.inv), before, "背包是满的，什么也没进去");
    assert!(game.loose_items().count() >= 1, "挖下的方块落在地上");
}

#[test]
fn creative_digging_leaves_no_drop() {
    let (items, _) = default_items().unwrap();
    let mut game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let mut inv = game.bindings().creative_kit(&items, game.registry());
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    settle(&mut game, &mut s);
    dig_down(&mut game, &mut s, 3.0);
    assert_eq!(game.loose_items().count(), 0);
}

#[test]
fn q_throws_one_and_ctrl_q_throws_the_whole_stack() {
    let (items, _) = default_items().unwrap();
    let mut game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let dirt = items.id("dirt").unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(0, Some(ItemStack::new(dirt, 5)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    settle(&mut game, &mut s);
    assert!(game.throw_held(&mut s, false));
    assert_eq!(total(s.inv), 4);
    assert_eq!(game.loose_items().map(|d| d.count).sum::<u32>(), 1);
    assert!(game.throw_held(&mut s, true));
    assert_eq!(total(s.inv), 0);
    assert_eq!(game.loose_items().map(|d| d.count).sum::<u32>(), 5);
    assert!(!game.throw_held(&mut s, false), "手里没东西什么也不丢");
    // 刚丢出的东西有拾取冷却，不会立刻被吸回来。
    for _ in 0..30 {
        game.frame_with(&FrameInput::default(), 0.016, &mut s);
    }
    assert_eq!(total(s.inv), 0);
}

#[test]
fn a_thrown_item_can_be_picked_up_again_after_the_cooldown() {
    let (items, _) = default_items().unwrap();
    let mut game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let dirt = items.id("dirt").unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    settle(&mut game, &mut s);
    let at = game.player().body.pos;
    game.drop_item([at.x, at.y + 0.5, at.z], ItemStack::new(dirt, 3), 64, 0.2);
    for _ in 0..120 {
        game.frame_with(&FrameInput::default(), 0.016, &mut s);
    }
    assert_eq!(total(s.inv), 3);
    assert_eq!(game.loose_items().count(), 0);
}

#[test]
fn drops_on_the_ground_survive_a_save() {
    let (items, _) = default_items().unwrap();
    let d: PathBuf = std::env::temp_dir().join(format!("mw-play-drops-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let dirt = items.id("dirt").unwrap();
    {
        let mut g = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
        g.drop_item([0.5, 80.0, 0.5], ItemStack::new(dirt, 7), 64, 5.0);
        g.save().unwrap();
    }
    let g = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
    let got: Vec<_> = g.loose_items().map(|x| (x.item, x.count)).collect();
    assert_eq!(got, vec![(dirt.0, 7)]);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn bare_hand_digging_in_survival_yields_an_item_that_is_picked_up() {
    let (items, _) = default_items().unwrap();
    let mut game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    settle(&mut game, &mut s);
    dig_down(&mut game, &mut s, 6.0);
    let on_ground: u32 = game.loose_items().map(|d| d.count).sum();
    assert!(
        total(s.inv) + on_ground >= 1,
        "挖了方块却既没进背包也没落在地上"
    );
    // 再等一会儿，落在脚边的被吸进背包。
    for _ in 0..200 {
        game.frame_with(&FrameInput::default(), 0.016, &mut s);
    }
    assert!(total(s.inv) >= 1, "站在掉落物旁边应当拾取");
}
