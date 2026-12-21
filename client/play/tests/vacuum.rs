//! 吸物箱从真实方块事件和玩家输入进入单机模拟，在掉落实体与共享箱子之间转移。
#![cfg(feature = "factory")]

mod actions_kit;

use actions_kit::{cfg, Rig};
use mw_play::{Mode, ThreadBudget, VoxelGame};
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry, AIR};
use std::time::Duration;

fn place(rig: &mut Rig) {
    rig.game
        .set_block(rig.floor, rig.block("base:chest_vacuum"))
        .unwrap();
    rig.game.frame(&Default::default(), 0.);
}

fn nearby(at: BlockPos, dx: f32) -> [f32; 3] {
    [at.x as f32 + dx + 0.5, at.y as f32 + 1.5, at.z as f32 + 0.5]
}

#[test]
fn right_click_with_a_card_records_samples_and_right_click_again_clears() {
    let mut rig = Rig::new(Mode::Survival);
    place(&mut rig);
    let at = rig.floor;
    let chest = rig.game.chest_at(at).unwrap();
    chest.write().unwrap().give(rig.stack("stone", 1));
    rig.inv
        .inv
        .set(0, Some(rig.stack("filter_card_snapshot", 1)));
    rig.frame(
        &FrameInput {
            mouse_delta: glam::Vec2::new(0., 4000.),
            ..Default::default()
        },
        0.,
        Mode::Survival,
    );
    let click = FrameInput {
        use_pressed: true,
        ..Default::default()
    };
    rig.frame(&click, 0., Mode::Survival);
    assert_eq!(rig.game.vacuum_filter(at).unwrap(), ["stone"]);
    chest.write().unwrap().take(1, &|_| true);
    assert!(rig.game.drop_by_key(nearby(at, -2.), "stone", 5));
    assert!(rig.game.drop_by_key(nearby(at, 2.), "coal", 8));
    rig.game.frame(&Default::default(), 0.25);
    assert_eq!(chest.read().unwrap().total(), 0);
    rig.game.frame(&Default::default(), 0.25);
    assert_eq!(chest.read().unwrap().count_of(rig.id("stone").0), 5);
    assert_eq!(rig.game.loose_items().next().unwrap().count, 8);
    rig.frame(&click, 0., Mode::Survival);
    assert_eq!(rig.game.vacuum_filter(at), None);
    assert_eq!(rig.count("filter_card_snapshot"), 1);
    rig.game.frame(&Default::default(), 0.5);
    assert_eq!(chest.read().unwrap().total(), 13);
    assert_eq!(rig.game.loose_items().count(), 0);
}

#[test]
fn partial_then_full_container_leaves_the_same_pile_with_its_remainder() {
    let mut rig = Rig::new(Mode::Survival);
    place(&mut rig);
    let at = rig.floor;
    let chest = rig.game.chest_at(at).unwrap();
    let stone = rig.id("stone");
    let max = rig.items.max_stack(stone);
    let mut slots = vec![Some(rig.stack("dirt", rig.items.max_stack(rig.id("dirt")))); 27];
    slots[26] = Some(rig.stack("stone", max - 3));
    assert!(chest.write().unwrap().restore_slots(slots));
    assert!(rig.game.drop_by_key(nearby(at, 1.), "stone", 8));
    let id = rig.game.loose_items().next().unwrap().id;
    for _ in 0..2 {
        rig.game.frame(&Default::default(), 0.5);
        assert_eq!(chest.read().unwrap().count_of(stone.0), max);
        let left: Vec<_> = rig.game.loose_items().map(|d| (d.id, d.count)).collect();
        assert_eq!(left, [(id, 5)]);
    }
    chest.write().unwrap().take(5, &|item| item == stone.0);
    rig.game.frame(&Default::default(), 0.5);
    assert_eq!(chest.read().unwrap().count_of(stone.0), max);
    assert_eq!(rig.game.loose_items().count(), 0);
}

#[test]
fn save_between_pulses_keeps_the_deadline_and_removal_does_not_leave_a_collector() {
    let dir = std::env::temp_dir().join(format!("mw-play-vacuum-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut rig = Rig::open(Some(dir.clone()), Mode::Survival);
    place(&mut rig);
    let at = rig.floor;
    let block = rig.block("base:chest_vacuum");
    rig.game
        .set_vacuum_filter(at, Some(vec!["stone".into()]))
        .unwrap();
    assert!(rig.game.drop_by_key(nearby(at, 2.), "stone", 7));
    rig.game.frame(&Default::default(), 0.375);
    let before = rig.game.global_time_ms();
    rig.game.save().unwrap();
    drop(rig);
    let mut g = VoxelGame::open(Some(dir.clone()), 2026, cfg()).unwrap();
    for _ in 0..500 {
        g.frame(&Default::default(), 0.);
        if g.block(at) == Some(block) {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(g.global_time_ms(), before);
    assert_eq!(g.vacuum_filter(at).unwrap(), ["stone"]);
    let chest = g.chest_at(at).unwrap();
    g.frame(&Default::default(), 0.0625);
    assert_eq!(chest.read().unwrap().total(), 0);
    g.frame(&Default::default(), 0.0625);
    assert_eq!(chest.read().unwrap().total(), 7);
    g.set_block(at, AIR).unwrap();
    g.save().unwrap(); // 还没有运行下一帧。
    assert!(g.vacuum_filter(at).is_none());
    g.frame(&Default::default(), 1.);
    assert_eq!(g.loose_items().map(|d| d.count).sum::<u32>(), 7);
    assert!(g.chest_at(at).is_none());
    drop(g);
    std::fs::remove_dir_all(dir).unwrap();
}

fn contest(sim: usize, frames: usize) -> (u32, u32, u32) {
    let mut game = VoxelGame::open_profile_with_budget(
        &Default::default(),
        None,
        2026,
        cfg(),
        Default::default(),
        ThreadBudget {
            sim,
            chunks: 2,
            reserved: 1,
        },
    )
    .unwrap();
    assert_eq!(game.industry_threads(), sim);
    let pos = game.player().body.pos.floor().as_ivec3();
    let at = BlockPos::new(pos.x, pos.y + 1, pos.z);
    let other = at.offset([1, 0, 0]);
    for _ in 0..500 {
        game.frame(&Default::default(), 0.);
        if game.block(at).is_some() && game.block(other).is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    let block = game.registry().lookup("base:chest_vacuum").unwrap();
    game.set_block(other, block).unwrap();
    game.set_block(at, block).unwrap();
    game.frame(&Default::default(), 0.);
    let (items, _) = mw_play::default_items().unwrap();
    let coal = items.id("coal").unwrap();
    game.drop_item(
        nearby(at, 0.5),
        mw_items::ItemStack::new(coal, 9),
        items.max_stack(coal),
        0.75,
    );
    for _ in 0..frames {
        game.frame(&Default::default(), 1. / frames as f32);
    }
    let left = game.chest_at(at).unwrap().read().unwrap().total();
    let right = game.chest_at(other).unwrap().read().unwrap().total();
    let piles = game.loose_items().map(|d| d.count).sum();
    (left, right, piles)
}

#[test]
fn contested_pile_agrees_across_frame_lengths_and_industry_threads() {
    let serial = contest(1, 1);
    assert_eq!(serial, (9, 0, 0));
    assert_eq!(contest(4, 64), serial);
}

#[test]
fn first_frame_counts_toward_the_period_and_disabled_logistics_cannot_absorb() {
    let mut rig = Rig::new(Mode::Survival);
    let at = rig.floor;
    rig.game
        .set_block(at, rig.block("base:chest_vacuum"))
        .unwrap();
    assert!(rig.game.drop_by_key(nearby(at, 1.), "coal", 2));
    rig.game.frame(&Default::default(), 0.5);
    let chest = rig.game.chest_at(at).unwrap();
    assert_eq!(chest.read().unwrap().total(), 2);
    rig.game.set_vacuum_filter(at, Some(vec![])).unwrap();
    assert!(rig.game.drop_by_key(nearby(at, 1.), "coal", 3));
    rig.game.frame(&Default::default(), 0.5);
    assert_eq!(chest.read().unwrap().total(), 2);
    rig.game.set_vacuum_filter(at, None).unwrap();
    rig.game
        .disable_module(mw_mod_logistics::LOGISTICS_ID)
        .unwrap();
    rig.game.frame(&Default::default(), 0.5);
    assert_eq!(chest.read().unwrap().total(), 2);
    assert_eq!(rig.game.loose_items().next().unwrap().count, 3);
}
