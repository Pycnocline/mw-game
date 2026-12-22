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
