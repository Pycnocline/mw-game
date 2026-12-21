//! 动力服后期组经 `GearSystem` 命令走通。期望值按规则常量手算：二级电池 100000、每秒充 200，
//! 二级电钻 40000、每次 50，推进背带 200000、上升每秒 100、定高 50、滑翔 20，护盾每点伤害 200，
//! 急救冷却 300000 毫秒，药剂上限 3。

use mw_mod_gear::GearSystem;
use mw_runtime::System;

fn run(s: &mut GearSystem, t: u64, c: &str) -> Vec<u8> {
    s.command(t, c.as_bytes())
        .unwrap_or_else(|e| panic!("{c}: {e}"))
}

fn num(b: Vec<u8>) -> u32 {
    u32::from_le_bytes(b[..4].try_into().unwrap())
}

fn kit(s: &mut GearSystem) {
    for id in [
        "base:suit_battery_t2",
        "base:suit_drill_t2",
        "base:suit_thruster_t3",
        "base:suit_shield_chest_t4",
    ] {
        run(s, 0, &format!("suit_fit {id}"));
    }
}

fn charge(s: &GearSystem, slot: &str) -> u32 {
    let v = s.snapshot().later.suit;
    v.parts.iter().find(|p| p.slot == slot).unwrap().charge
}

#[test]
fn battery_charges_other_parts_by_rate_and_stock() {
    let mut s = GearSystem::empty();
    assert!(s.command(0, b"suit_fit base:suit_battery_t3").is_err());
    kit(&mut s);
    assert_eq!(num(run(&mut s, 0, "suit_power battery 100000")), 100_000);
    assert_eq!(num(run(&mut s, 0, "suit_power battery 5")), 0);
    // 10 秒 * 200 = 2000，先充电钻。
    assert_eq!(num(run(&mut s, 0, "suit_charge 10")), 2_000);
    // 300 秒预算 60000：电钻再收 38000，推进背带收 22000。
    assert_eq!(num(run(&mut s, 0, "suit_charge 300")), 60_000);
    assert_eq!(
        [
            charge(&s, "battery"),
            charge(&s, "drill"),
            charge(&s, "thruster"),
            charge(&s, "shield_chest")
        ],
        [38_000, 40_000, 22_000, 0]
    );
    // 电池关闭后不充电。
    run(&mut s, 0, "suit_switch battery 0");
    assert!(s.command(0, b"suit_charge 1").is_err());
}

#[test]
fn drill_precise_needs_tier_four() {
    let mut s = GearSystem::empty();
    kit(&mut s);
    run(&mut s, 0, "suit_power drill 120");
    assert_eq!(run(&mut s, 0, "suit_dig area 5"), vec![5, 0, 0, 0, 0]);
    assert!(s.command(0, b"suit_dig precise 5").is_err());
    // 四级电钻容量登记册未给，必须传入；精准恒采 1 格并保留原样掉落。
    run(&mut s, 0, "suit_fit base:suit_drill_t4 1000");
    run(&mut s, 0, "suit_power drill 60");
    assert_eq!(run(&mut s, 0, "suit_dig precise 5"), vec![1, 0, 0, 0, 1]);
    assert_eq!(charge(&s, "drill"), 10);
    // 电量不足：错误且不变。
    assert!(s.command(0, b"suit_dig area 3").is_err());
    assert_eq!(charge(&s, "drill"), 10);
}

#[test]
fn thruster_modes_and_depletion() {
    let mut s = GearSystem::empty();
    kit(&mut s);
    run(&mut s, 0, "suit_power thruster 1000");
    // 上升 3 秒耗 300，再滑翔 5 秒耗 100，余 600。
    run(&mut s, 0, "suit_thrust ascend 3");
    run(&mut s, 0, "suit_thrust glide 5");
    assert_eq!(charge(&s, "thruster"), 600);
    // 定高要先开悬停开关：4 秒 * 50 = 200。
    assert!(s.command(0, b"suit_thrust hover_lock 4").is_err());
    run(&mut s, 0, "suit_hover 1");
    assert_eq!(
        run(&mut s, 0, "suit_thrust hover_lock 4"),
        [4, 0, 0, 0, 200, 0, 0, 0, 0]
    );
    // 剩 400：上升 5 秒只能推 4 秒，耗 400，电量耗尽。
    assert_eq!(
        run(&mut s, 0, "suit_thrust ascend 5"),
        [4, 0, 0, 0, 144, 1, 0, 0, 1]
    );
    assert_eq!(charge(&s, "thruster"), 0);
}

#[test]
fn shield_needs_relay_and_costs_200_per_point() {
    let mut s = GearSystem::empty();
    kit(&mut s);
    run(&mut s, 0, "suit_power shield_chest 5000");
    assert!(s.command(0, b"suit_shield 30").is_err());
    run(&mut s, 0, "suit_relay 1");
    // 5000 / 200 = 25 点可挡，30 点伤害落 5 点。
    assert_eq!(run(&mut s, 0, "suit_shield 30"), [25, 0, 0, 0, 5, 0, 0, 0]);
    assert_eq!(charge(&s, "shield_chest"), 0);
}

#[test]
fn medkit_cooldown_vials_and_status_panel() {
    let mut s = GearSystem::empty();
    kit(&mut s);
    run(&mut s, 0, "suit_power battery 100000");
    // 药剂最多 3 支：放 5 支溢出 2。
    assert_eq!(num(run(&mut s, 0, "suit_vials 5")), 2);
    run(&mut s, 0, "suit_medkit 1000");
    assert_eq!(
        (charge(&s, "battery"), s.snapshot().later.suit.vials),
        (99_000, 2)
    );
    assert!(s.command(299_999, b"suit_medkit 1000").is_err());
    run(&mut s, 300_000, "suit_medkit 1000");
    assert_eq!(s.snapshot().later.suit.medkit_ready_at_ms, 600_000);
    run(&mut s, 600_000, "suit_medkit 1000");
    assert!(s.command(900_000, b"suit_medkit 1000").is_err());
    let text = String::from_utf8(run(&mut s, 900_000, "suit_status")).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "背包电池：开，电量 97000/100000");
    assert_eq!(*lines.last().unwrap(), "护盾中继：未连接，护盾不会生效");
}

#[test]
fn suit_state_roundtrips_and_rejects_garbage() {
    let mut s = GearSystem::empty();
    kit(&mut s);
    run(&mut s, 0, "suit_power battery 50000");
    run(&mut s, 0, "suit_charge 7");
    run(&mut s, 0, "suit_relay 1");
    run(&mut s, 0, "suit_hover 1");
    run(&mut s, 0, "suit_vials 2");
    run(&mut s, 1_000, "suit_medkit 10");
    run(&mut s, 1_000, "suit_switch thruster 0");
    let r = s.restore(s.version(), &s.save()).unwrap();
    assert_eq!(r.snapshot(), s.snapshot());
    assert_eq!(r.save(), s.save());
    assert_eq!(charge(&r, "drill"), 1_400);
    let mut bad = s.save();
    bad.push(0);
    assert!(s.restore(s.version(), &bad).is_err());
}
