//! 工具改装、材料特性、饰品栏、修补包与木桩经 `GearSystem` 命令走通。
//! 期望值按材料表（登记册）与规则常量手算：钢 效率 7/耐久 800、铁 5/350、青铜 6/400、
//! 钛 9/1100、骨 3/100、镍钢 6/950；握柄木系数 100、箍件木加值 0。

use mw_mod_gear::GearSystem;
use mw_runtime::System;

fn run(s: &mut GearSystem, t: u64, c: &str) -> Vec<u8> {
    s.command(t, c.as_bytes())
        .unwrap_or_else(|e| panic!("{c}: {e}"))
}

fn num(b: Vec<u8>) -> u32 {
    u32::from_le_bytes(b.try_into().unwrap())
}

#[test]
fn tough_blade_skips_every_fourth_wear() {
    let mut s = GearSystem::empty();
    run(&mut s, 0, "tool_craft 1 pickaxe steel wood wood");
    // 钢坚韧：8 次里第 4、8 次免扣，扣 6，剩 800 - 6。
    assert_eq!(num(run(&mut s, 0, "tool_use 1 8")), 794);
    // 再 4 次：第 9..12 次，第 12 次免扣，扣 3。
    assert_eq!(num(run(&mut s, 0, "tool_use 1 4")), 791);
    // 铁无特性，原样扣。
    run(&mut s, 0, "tool_craft 2 pickaxe iron wood wood");
    assert_eq!(num(run(&mut s, 0, "tool_use 2 8")), 342);
}

#[test]
fn mods_scale_stats_and_take_highest_per_kind() {
    let mut s = GearSystem::empty();
    run(&mut s, 0, "tool_craft 1 pickaxe steel wood wood");
    run(&mut s, 0, "tool_mod 1 reinforce 2");
    run(&mut s, 0, "tool_mod 1 haste 3");
    run(&mut s, 0, "tool_mod 1 haste 1");
    let v = s.snapshot().tools[0];
    // 耐久 800 * 135 / 100 = 1080；效率 7 * 130 / 100 = 9；同类取最高。
    assert_eq!((v.durability, v.efficiency), (1080, 9));
    assert_eq!((v.haste_percent, v.reinforce_percent), (30, 35));
    run(&mut s, 0, "tool_mod 1 reinforce 3");
    assert_eq!(s.snapshot().tools[0].durability, 1200);
    // 伐木改装件只能装在斧上；失败不留痕。
    let before = s.save();
    assert!(s.command(0, b"tool_mod 1 timber").is_err());
    assert!(s.command(0, b"tool_mod 1 haste 4").is_err());
    assert_eq!(s.save(), before);
    run(&mut s, 0, "tool_craft 2 axe iron wood wood");
    run(&mut s, 0, "tool_mod 2 timber");
    assert!(s.snapshot().tools[1].timber);
}

#[test]
fn light_trait_trinkets_and_mining_time() {
    let mut s = GearSystem::empty();
    // 骨斧：效率 3 + 轻巧 1 = 4；硬度 1。
    run(&mut s, 0, "tool_craft 1 axe bone wood wood");
    assert_eq!(s.snapshot().tools[0].efficiency, 4);
    // 方块硬度值 8：8000 / 4 = 2000 毫秒。
    assert_eq!(num(run(&mut s, 0, "tool_dig 1 1 8")), 2000);
    assert!(s.command(0, b"tool_dig 1 2 8").is_err());
    // 钢镐 效率 7；两枚挖掘戒指同类只取最高 30%：7 * 130 / 100 = 9。
    run(&mut s, 0, "tool_craft 2 pickaxe steel wood wood");
    assert_eq!(num(run(&mut s, 0, "tool_dig 2 3 18")), 2572);
    run(&mut s, 0, "trinket_equip base:trinket_miner_ring_1");
    run(&mut s, 0, "trinket_equip base:trinket_miner_ring_3");
    assert_eq!(num(run(&mut s, 0, "tool_dig 2 3 18")), 2000);
    let t = s.snapshot().trinkets;
    assert_eq!(t.effects, vec![("dig".to_string(), 30)]);
    assert_eq!(t.covered, vec!["base:trinket_miner_ring_1".to_string()]);
    // 戒指槽 2，已满；同一件不可重复；摘下后同类效果回落。
    assert!(s
        .command(0, b"trinket_equip base:trinket_miner_ring_2")
        .is_err());
    run(&mut s, 0, "trinket_unequip base:trinket_miner_ring_3");
    assert_eq!(s.snapshot().trinkets.effects, vec![("dig".to_string(), 10)]);
}

#[test]
fn regen_is_independent_of_command_spacing() {
    let mut a = GearSystem::empty();
    let mut b = GearSystem::empty();
    for s in [&mut a, &mut b] {
        run(s, 0, "tool_craft 1 pickaxe titanium wood wood");
        run(s, 0, "tool_use 1 5");
    }
    // 钛自愈：每 60 秒回 1 点。分两步到 120 秒与一步到 120 秒一致，磨损 5 - 2 = 3。
    run(&mut a, 59_999, "bag_add 1 cloth");
    run(&mut a, 120_000, "bag_add 2 cloth");
    run(&mut b, 120_000, "bag_add 2 cloth");
    assert_eq!(a.snapshot().tools[0].wear, 3);
    assert_eq!(b.snapshot().tools[0].wear, 3);
}

#[test]
fn keen_weapon_and_training_dummy() {
    let mut s = GearSystem::empty();
    run(&mut s, 0, "tool_craft 3 sword nickel_steel wood wood");
    assert_eq!(num(run(&mut s, 0, "tool_attack 3 5")), 7);
    assert!(s.command(0, b"tool_attack 9 5").is_err());
    run(&mut s, 0, "tool_craft 4 pickaxe iron wood wood");
    assert!(s.command(0, b"tool_attack 4 5").is_err());
    assert_eq!(num(run(&mut s, 1_000, "dummy_hit 1 3 5")), 7);
    run(&mut s, 1_500, "dummy_hit 1 3 5");
    let d = s.snapshot().dummies[0];
    assert_eq!(
        (d.last_hit, d.damage_per_second, d.total_damage),
        (Some(7), 14, 14)
    );
    run(&mut s, 2_000, "bag_add 1 cloth");
    // 1000 毫秒的一击恰好滑出 (1000, 2000] 窗口外，只剩 1500 的一击。
    assert_eq!(s.snapshot().dummies[0].damage_per_second, 7);
    // 三次命中各扣 1 点耐久：950 - 3。
    assert_eq!(s.snapshot().tools[0].wear, 3);
}

#[test]
fn conductive_ore_drop() {
    let mut s = GearSystem::empty();
    run(&mut s, 0, "tool_craft 1 pickaxe bronze wood wood");
    run(&mut s, 0, "tool_craft 2 pickaxe iron wood wood");
    assert_eq!(
        run(&mut s, 0, "tool_ore 1 iron_ore iron_ingot"),
        b"iron_ingot"
    );
    assert_eq!(run(&mut s, 0, "tool_ore 1 iron_ore -"), b"iron_ore");
    assert_eq!(
        run(&mut s, 0, "tool_ore 2 iron_ore iron_ingot"),
        b"iron_ore"
    );
}

#[test]
fn repair_kit_daily_limit_and_save_roundtrip() {
    let mut s = GearSystem::empty();
    run(&mut s, 0, "tool_craft 5 pickaxe iron wood wood");
    run(&mut s, 0, "tool_use 5 300");
    // 修补包恢复最大耐久 350 的 25%：87；每日 3 次，磨损 300 -> 39。
    for _ in 0..3 {
        assert_eq!(num(run(&mut s, 0, "kit_use 5 7")), 87);
    }
    let before = s.save();
    assert!(s.command(0, b"kit_use 5 7").is_err());
    assert_eq!(s.save(), before);
    // 存档往返后台账仍在，次日重置，恢复量取剩余磨损 39。
    let mut r = s.restore(s.version(), &s.save()).unwrap();
    assert!(r.command(0, b"kit_use 5 7").is_err());
    assert_eq!(num(run(&mut r, 0, "kit_use 5 8")), 39);
    assert!(r.command(0, b"kit_use 5 8").is_err());
    assert_eq!(r.snapshot().tools[0].wear, 0);
}

#[test]
fn full_state_roundtrips() {
    let mut s = GearSystem::empty();
    run(&mut s, 0, "tool_craft 1 pickaxe steel wood wood");
    run(&mut s, 0, "tool_mod 1 reinforce 1");
    run(&mut s, 0, "tool_use 1 5");
    run(&mut s, 0, "trinket_equip base:trinket_swift_belt_2");
    run(&mut s, 0, "tool_craft 2 sword nickel_steel wood wood");
    run(&mut s, 700, "dummy_hit 4 2 3");
    let r = s.restore(s.version(), &s.save()).unwrap();
    assert_eq!(r.snapshot(), s.snapshot());
    assert_eq!(r.save(), s.save());
    let mut bad = s.save();
    bad.push(0);
    assert!(s.restore(s.version(), &bad).is_err());
}
