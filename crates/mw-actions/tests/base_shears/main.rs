//! 剪刀完整回收、普通清理保留纤维/概率副产物、副手不生效、最后一点耐久与满包落地测试。

mod kit;

use kit::{Rig, GRASS_TUFT, LEAVES, LEAVES_BIRCH, ME, TALL_GRASS};
use mw_actions::{spec, OpKind, BREAK_TO_GROUND};
use mw_items::ItemStack;
use mw_runtime::action::{Place, Reason};

#[test]
fn main_hand_shears_yields_intact_plant_exclusively_even_on_last_durability() {
    for (pos, block, intact, bonus) in [
        ([16, 70, 3], LEAVES, "leaves", "sapling_oak"),
        ([16, 70, 3], LEAVES_BIRCH, "leaves_birch", "sapling_birch"),
        ([6, 70, 3], GRASS_TUFT, "grass_tuft", "seed_wheat"),
        ([6, 70, 3], TALL_GRASS, "tall_grass", "seed_wheat"),
    ] {
        let mut r = Rig::new(true, pos, block);
        let shears = ItemStack::new(r.items.id("shears").unwrap(), 1);
        let max_dur = r.items.get(shears.item).tool.unwrap().max_durability;
        let last_pt = r.items.damage_tool(shears, max_dur - 1).unwrap();
        r.join(pos, Some(last_pt), None, false);
        r.run_break(pos, 0).unwrap();
        assert_eq!(r.ground_count(intact), 1, "{intact}");
        assert_eq!(r.ground_count("fiber"), 0, "{intact}");
        assert_eq!(r.ground_count(bonus), 0, "{intact}");
        assert_eq!(r.bag_count(intact), 0, "生存产物先落地再拾取");
        assert_eq!(r.bag_count("shears"), 0, "最后一点耐久耗尽");
        assert_eq!(r.players.core(ME).unwrap().active().inv.get(0), None);
    }
}

#[test]
fn bare_hand_non_shears_and_offhand_shears_clear_and_drop_bonus_only() {
    for mode in ["bare", "axe", "iron_pick", "offhand_shears"] {
        for (pos, block, intact, expect_fiber, expect_bonus) in [
            ([16, 70, 3], LEAVES, "leaves", 0, Some("sapling_oak")),
            ([0, 70, 3], LEAVES, "leaves", 0, None),
            ([6, 70, 3], GRASS_TUFT, "grass_tuft", 1, Some("seed_wheat")),
            ([0, 70, 3], GRASS_TUFT, "grass_tuft", 1, None),
            ([6, 70, 3], TALL_GRASS, "tall_grass", 1, Some("seed_wheat")),
            ([0, 70, 3], TALL_GRASS, "tall_grass", 1, None),
        ] {
            let mut r = Rig::new(true, pos, block);
            let shears = Some(ItemStack::new(r.items.id("shears").unwrap(), 1));
            let (main, off) = match mode {
                "axe" => (
                    Some(ItemStack::new(r.items.id("iron_axe").unwrap(), 1)),
                    None,
                ),
                "iron_pick" => (
                    Some(ItemStack::new(r.items.id("iron_pick").unwrap(), 1)),
                    None,
                ),
                "offhand_shears" => (None, shears),
                _ => (None, None),
            };
            r.join(pos, main, off, false);
            r.run_break(pos, 0).unwrap();
            assert_eq!(r.ground_count(intact), 0, "{mode} {intact}");
            assert_eq!(r.ground_count("fiber"), expect_fiber, "{mode} {intact}");
            if let Some(b) = expect_bonus {
                assert_eq!(r.ground_count(b), 1, "{mode} {pos:?} {b}");
            } else {
                assert_eq!(r.ground_count("sapling_oak"), 0);
                assert_eq!(r.ground_count("seed_wheat"), 0);
            }
            assert_eq!(r.bag_count("fiber"), 0);
            assert_eq!(r.bag_count("sapling_oak"), 0);
            assert_eq!(r.bag_count("seed_wheat"), 0);
        }
    }
}

#[test]
fn full_bag_ground_mode_drops_both_fiber_and_seed_and_creative_yields_nothing() {
    let pos = [6, 70, 3];
    let mut r = Rig::new(true, pos, GRASS_TUFT);
    r.join(pos, None, None, false);
    let stone = ItemStack::new(r.items.id("stone").unwrap(), 64);
    let mut core = r.players.core(ME).unwrap().clone();
    for i in 0..core.active().inv.len() {
        core.active_mut().inv.set(i, Some(stone));
    }
    r.players.insert(ME, core, 0);
    let out = r.run_break(pos, BREAK_TO_GROUND).unwrap();
    assert_eq!(r.ground_count("fiber"), 1);
    assert_eq!(r.ground_count("seed_wheat"), 1);
    assert_eq!(r.ground_count("grass_tuft"), 0);
    assert!(out
        .ledger
        .check_conservation(spec(OpKind::Break).allowed)
        .is_ok());
    assert!(out
        .ledger
        .0
        .iter()
        .all(|(_, p, _)| *p != Place::Mint(Reason::Spawn)));

    // 创造模式无产物、无磨损。
    let mut r = Rig::new(true, pos, GRASS_TUFT);
    let shears = ItemStack::new(r.items.id("shears").unwrap(), 1);
    r.join(pos, Some(shears), None, true);
    r.run_break(pos, 0).unwrap();
    assert_eq!(r.ground_count("grass_tuft"), 0);
    assert_eq!(r.ground_count("fiber"), 0);
    assert_eq!(r.ground_count("seed_wheat"), 0);
    assert_eq!(
        r.players.core(ME).unwrap().active().inv.get(0),
        Some(shears)
    );

    // 无农耕包普通世界：草丛仍掉纤维，跳过未注册麦种；树叶无产物。
    let mut r = Rig::new(false, pos, GRASS_TUFT);
    r.join(pos, None, None, false);
    r.run_break(pos, 0).unwrap();
    assert_eq!(r.ground_count("fiber"), 1);
    let lpos = [16, 70, 3];
    let mut r = Rig::new(false, lpos, LEAVES);
    r.join(lpos, None, None, false);
    r.run_break(lpos, 0).unwrap();
    assert_eq!(r.ground_count("leaves"), 0);
}
