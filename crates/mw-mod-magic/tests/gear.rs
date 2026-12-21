//! 谐质装备宿主的契约。期望值按规则数值手算（盾 20、脱战 30 秒回满、滋养冷却 10 秒、远伸 +2、水行 1 毫升/秒 +50%、收纳 27 格、囊 4096）。

use mw_mod_magic::MagicGear;
use mw_runtime::System;

fn run(g: &mut MagicGear, p: u64, now: u64, cmd: &str) -> Result<Vec<u8>, String> {
    g.command_as(p, now, cmd.as_bytes())
}
fn n(v: Vec<u8>) -> u32 {
    u32::from_le_bytes(v.try_into().unwrap())
}

#[test]
fn shield_absorbs_then_recovers_after_quiet_time() {
    let mut g = MagicGear::default();
    assert!(run(&mut g, 1, 0, "hit 5").is_err());
    run(&mut g, 1, 0, "equip shield").unwrap();
    assert!(run(&mut g, 1, 0, "equip shield").is_err());
    assert_eq!(n(run(&mut g, 1, 1_000, "hit 15").unwrap()), 0); // 余 5
    assert_eq!(n(run(&mut g, 1, 2_000, "hit 10").unwrap()), 5); // 余 0
                                                                // 距上次受击 30 秒回满，再吸收 3，余 17。
    assert_eq!(n(run(&mut g, 1, 32_000, "hit 3").unwrap()), 0);
    assert_eq!(n(run(&mut g, 1, 32_000, "hit 100").unwrap()), 83);
    // 另一名玩家互不影响。
    assert!(run(&mut g, 2, 32_000, "hit 1").is_err());
}

#[test]
fn nourish_eats_below_half_with_ten_second_cooldown() {
    let mut g = MagicGear::default();
    run(&mut g, 1, 0, "equip nourish").unwrap();
    assert_eq!(run(&mut g, 1, 1_000, "eat 4 10 1").unwrap(), [1]);
    assert_eq!(run(&mut g, 1, 6_000, "eat 4 10 1").unwrap(), [0]);
    assert_eq!(run(&mut g, 1, 11_000, "eat 5 10 1").unwrap(), [0]); // 5*2 不小于 10
    assert_eq!(run(&mut g, 1, 12_000, "eat 4 10 0").unwrap(), [0]); // 没食物
    assert_eq!(run(&mut g, 1, 13_000, "eat 4 10 1").unwrap(), [1]);
}

#[test]
fn reach_and_swim() {
    let mut g = MagicGear::default();
    assert_eq!(n(run(&mut g, 1, 0, "reach 5").unwrap()), 5);
    run(&mut g, 1, 0, "equip reach").unwrap();
    assert_eq!(n(run(&mut g, 1, 0, "reach 5").unwrap()), 7);
    run(&mut g, 1, 0, "equip swim").unwrap();
    // 2 秒扣 2 毫升，速度 1500‰。
    let out = run(&mut g, 1, 2_000, "swim 1 10").unwrap();
    assert_eq!((n(out[..4].to_vec()), n(out[4..].to_vec())), (1_500, 8));
    // 上岸：不扣费、速度 1000，并自动停止；再下水也不再生效。
    let out = run(&mut g, 1, 3_000, "swim 0 8").unwrap();
    assert_eq!((n(out[..4].to_vec()), n(out[4..].to_vec())), (1_000, 8));
    let out = run(&mut g, 1, 4_000, "swim 1 8").unwrap();
    assert_eq!(n(out[..4].to_vec()), 1_000);
}

#[test]
fn pouch_and_single_bag_hold_items_and_refuse_to_vanish() {
    let mut g = MagicGear::default();
    run(&mut g, 1, 0, "equip pouch").unwrap();
    assert_eq!(
        n(run(&mut g, 1, 0, "pouch_put base:stone 100 64").unwrap()),
        0
    );
    assert_eq!(
        n(run(&mut g, 1, 0, "pouch_take base:stone 70").unwrap()),
        70
    );
    assert_eq!(
        n(run(&mut g, 1, 0, "pouch_take base:stone 70").unwrap()),
        30
    );
    run(&mut g, 1, 0, "pouch_put base:stone 1 64").unwrap();
    assert!(run(&mut g, 1, 0, "unequip pouch").is_err());
    run(&mut g, 1, 0, "pouch_take base:stone 1").unwrap();
    run(&mut g, 1, 0, "unequip pouch").unwrap();
    run(&mut g, 1, 0, "equip bag").unwrap();
    assert_eq!(n(run(&mut g, 1, 0, "bag_put base:dirt 5000").unwrap()), 904);
    assert!(run(&mut g, 1, 0, "bag_put base:sand 1").unwrap() == 1u32.to_le_bytes());
    assert_eq!(run(&mut g, 1, 0, "bag_place").unwrap(), b"base:dirt");
    assert!(run(&mut g, 1, 0, "unequip bag").is_err());
}

#[test]
fn save_round_trip_and_rejects_damage() {
    let mut g = MagicGear::default();
    for c in [
        "equip shield",
        "equip nourish",
        "equip reach",
        "equip swim",
        "equip pouch",
        "equip bag",
    ] {
        run(&mut g, 7, 0, c).unwrap();
    }
    run(&mut g, 7, 500, "hit 6").unwrap();
    run(&mut g, 7, 1_500, "swim 1 10").unwrap();
    run(&mut g, 7, 1_500, "pouch_put base:stone 3 64").unwrap();
    run(&mut g, 7, 1_500, "bag_put base:dirt 9").unwrap();
    run(&mut g, 9, 0, "equip reach").unwrap();
    let bytes = g.save();
    let back = g.restore(g.version(), &bytes).unwrap();
    assert_eq!(back, g);
    assert!(g.restore(g.version(), &bytes[..bytes.len() - 1]).is_err());
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(g.restore(g.version(), &extra).is_err());
    assert!(g.command(0, b"equip shield").is_err());
}
