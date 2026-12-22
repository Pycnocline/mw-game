//! 谐盾护符（单机）：戴上后先由护盾吸收直接命中，摘下即失效。
#![cfg(feature = "factory")]

use mw_items::{ItemStack, PlayerInv};
use mw_play::{DamageSource, Mode, Survival, VoxelGame};
use mw_stream::StreamConfig;

/// 护符槽是最后一格饰品槽。
const CHARM_SLOT: usize = 5;

#[test]
fn a_worn_shield_charm_soaks_hits() {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open(None, 941, cfg).unwrap();
    let (items, _) = mw_play::default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let charm = items.id("charm_shield").expect("护符已登记");
    inv.cursor.0 = Some(ItemStack::new(charm, 1));
    inv.click_trinket(&items, CHARM_SLOT);
    assert!(inv.loadout(&items).shielded(), "护符槽收得下");
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    game.frame_with(&Default::default(), 0.05, &mut s);
    let full = game.vitals_view().health;
    // 护盾 20 点：第一下 15 全挡，第二下 8 只穿过 3。
    assert!(game.apply_damage(DamageSource::Turret, 15).is_none());
    assert_eq!(game.vitals_view().health, full);
    game.apply_damage(DamageSource::Turret, 8).unwrap();
    assert_eq!(game.vitals_view().health, full - 3);
}

fn game_wearing(seed: i64, key: &str) -> (VoxelGame, PlayerInv, mw_items::ItemRegistry) {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let game = VoxelGame::open(None, seed, cfg).unwrap();
    let (items, _) = mw_play::default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let charm = items.id(key).expect("护符已登记");
    inv.cursor.0 = Some(ItemStack::new(charm, 1));
    inv.click_trinket(&items, CHARM_SLOT);
    (game, inv, items)
}

#[test]
fn a_worn_reach_charm_extends_and_removal_restores() {
    let (mut game, mut inv, items) = game_wearing(942, "charm_reach");
    let base = game.player().cfg.reach;
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    game.frame_with(&Default::default(), 0.05, &mut s);
    assert_eq!(game.player().cfg.reach, base + 2.0);
    s.inv.click_trinket(&items, CHARM_SLOT);
    game.frame_with(&Default::default(), 0.05, &mut s);
    assert_eq!(game.player().cfg.reach, base);
}

#[test]
fn a_worn_nourish_charm_eats_for_a_hungry_player() {
    let (mut game, mut inv, items) = game_wearing(943, "charm_nourish");
    let food = items
        .ids()
        .into_iter()
        .find(|&id| items.get(id).food.is_some())
        .expect("物品表里有食物");
    inv.inv.set(3, Some(ItemStack::new(food, 2)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    assert!(game.set_diet(mw_play::Intensity::Standard, true));
    game.restore_hunger("standard 3");
    assert_eq!(game.hunger_view().bar, 3);
    for _ in 0..2 {
        game.frame_with(&Default::default(), 0.05, &mut s);
    }
    assert!(game.hunger_view().bar > 3, "饿着就自己吃");
    assert_eq!(s.inv.inv.get(3).map(|h| h.count), Some(1));
    // 冷却中不会接着吃。
    game.restore_hunger("standard 3");
    game.frame_with(&Default::default(), 0.05, &mut s);
    assert_eq!(s.inv.inv.get(3).map(|h| h.count), Some(1));
}
