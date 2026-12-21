//! 后期护甲组经 `GearSystem` 命令走通。期望值按规则常量手算：甲片用量头 2、胸 4、腿 3、脚 2；
//! 衬里耐久皮 100、布 150、钢丝网 300；整套加成磨损 ×80% 向上取整；防火冷却 5000 毫秒。

use mw_mod_gear::GearSystem;
use mw_runtime::System;

fn run(s: &mut GearSystem, t: u64, c: &str) -> Vec<u8> {
    s.command(t, c.as_bytes())
        .unwrap_or_else(|e| panic!("{c}: {e}"))
}

fn num(b: Vec<u8>) -> u32 {
    u32::from_le_bytes(b.try_into().unwrap())
}

/// 穿一整套同材料护甲：编号 1..=4 对应头胸腿脚，衬里均为钢丝网（耐久 300）。
fn full_set(s: &mut GearSystem, plate: &str) {
    for (id, slot, n) in [
        (1, "head", 2),
        (2, "chest", 4),
        (3, "legs", 3),
        (4, "feet", 2),
    ] {
        run(
            s,
            0,
            &format!("armor_assemble {id} {slot} {plate} wire_mesh plain {n}"),
        );
        run(s, 0, &format!("armor_equip {id}"));
    }
}

#[test]
fn assemble_checks_plates_and_mod_slots() {
    let mut s = GearSystem::empty();
    assert!(s
        .command(0, b"armor_assemble 1 head steel cloth plain 1")
        .is_err());
    run(&mut s, 0, "armor_assemble 1 head steel cloth plain 2");
    assert!(s
        .command(0, b"armor_assemble 1 head steel cloth plain 2")
        .is_err());
    assert!(s
        .command(0, b"armor_assemble 2 neck steel cloth plain 2")
        .is_err());
    // 助跳只能装脚；水下呼吸装头；槽位只有 2 个。
    assert!(s.command(0, b"armor_mod 1 step").is_err());
    run(&mut s, 0, "armor_mod 1 breath");
    run(&mut s, 0, "armor_mod 1 fireproof");
    assert!(s.command(0, b"armor_mod 1 featherfall").is_err());
    let v = &s.snapshot().later.armor.pieces[0];
    assert_eq!(
        (v.durability, v.mods.clone()),
        (150, vec!["breath".to_string(), "fireproof".to_string()])
    );
}

#[test]
fn set_bonus_reduces_wear_until_a_piece_breaks() {
    let mut s = GearSystem::empty();
    full_set(&mut s, "steel");
    assert!(s.snapshot().later.armor.set_bonus);
    // 10 * 80 / 100 = 8；1 点向上取整仍为 1。
    assert_eq!(num(run(&mut s, 0, "armor_wear 1 10")), 8);
    assert_eq!(num(run(&mut s, 0, "armor_wear 1 1")), 1);
    // 磨损封顶于耐久 300：已有 9，再来 1000 -> 800 封顶，只增 291。
    assert_eq!(num(run(&mut s, 0, "armor_wear 1 1000")), 291);
    let a = s.snapshot().later.armor;
    assert!(a.pieces[0].broken && !a.set_bonus);
    // 损坏后整套加成失效：原样磨损。
    assert_eq!(num(run(&mut s, 0, "armor_wear 2 10")), 10);
    // 修复至多恢复已有磨损：先 5 点，再要 400 只恢复剩下 286。
    assert_eq!(num(run(&mut s, 0, "armor_repair 1 5")), 5);
    assert_eq!(num(run(&mut s, 0, "armor_repair 1 400")), 295);
    assert!(s.snapshot().later.armor.set_bonus);
}

#[test]
fn mixed_tiers_get_no_bonus_and_unequipped_wear_is_raw() {
    let mut s = GearSystem::empty();
    full_set(&mut s, "steel");
    run(&mut s, 0, "armor_assemble 9 head bronze cloth plain 2");
    run(&mut s, 0, "armor_equip 9");
    assert_eq!(num(run(&mut s, 0, "armor_wear 9 10")), 10);
    assert_eq!(s.snapshot().later.armor.worn, vec![9, 2, 3, 4]);
    run(&mut s, 0, "armor_unequip head");
    assert!(s.command(0, b"armor_unequip head").is_err());
    assert_eq!(num(run(&mut s, 0, "armor_wear 4 10")), 10);
    // 穿着中的护甲不能拆解，脱下的可以。
    assert!(s.command(0, b"armor_scrap 4").is_err());
    run(&mut s, 0, "armor_scrap 9");
    assert_eq!(s.snapshot().later.armor.pieces.len(), 4);
}

#[test]
fn featherfall_halves_and_fireproof_cools_down() {
    let mut s = GearSystem::empty();
    run(&mut s, 0, "armor_assemble 1 chest steel cloth plain 4");
    run(&mut s, 0, "armor_assemble 2 legs steel cloth plain 3");
    run(&mut s, 0, "armor_mod 1 featherfall");
    run(&mut s, 0, "armor_mod 2 fireproof");
    // 没穿时不生效，也不占冷却。
    assert_eq!(num(run(&mut s, 0, "armor_fall 17")), 17);
    assert_eq!(run(&mut s, 0, "armor_lava"), vec![0]);
    run(&mut s, 0, "armor_equip 1");
    run(&mut s, 0, "armor_equip 2");
    assert_eq!(num(run(&mut s, 0, "armor_fall 17")), 8);
    assert_eq!(run(&mut s, 1_000, "armor_lava"), vec![1]);
    assert_eq!(run(&mut s, 5_999, "armor_lava"), vec![0]);
    assert_eq!(run(&mut s, 6_000, "armor_lava"), vec![1]);
    assert_eq!(s.snapshot().later.armor.fireproof_ready_at_ms, 11_000);
    // 缓降件所在护甲损坏后不再减半。
    run(&mut s, 6_000, "armor_wear 1 150");
    assert_eq!(num(run(&mut s, 6_000, "armor_fall 17")), 17);
}

#[test]
fn armor_state_roundtrips_and_rejects_garbage() {
    let mut s = GearSystem::empty();
    full_set(&mut s, "titanium");
    run(&mut s, 0, "armor_mod 4 step");
    run(&mut s, 0, "armor_mod 3 fireproof");
    run(&mut s, 2_000, "armor_wear 2 40");
    run(&mut s, 2_000, "armor_lava");
    let r = s.restore(s.version(), &s.save()).unwrap();
    assert_eq!(r.snapshot(), s.snapshot());
    assert_eq!(r.save(), s.save());
    assert_eq!(r.snapshot().later.armor.pieces[1].wear, 32);
    let mut bad = s.save();
    bad.push(0);
    assert!(s.restore(s.version(), &bad).is_err());
}
