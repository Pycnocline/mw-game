//! 鹤嘴锄与重劈刀组经 `GearSystem` 命令走通：组装、挖掘类别、拆解熔炼、铸模、近战位、样板箱、提示。
//! 期望值按材料表手算：铁 效率 5/耐久 350/硬度 2；钢 800、骨握柄系数 90（800*90/100=720）；
//! 碎片 4 换 1 份，1 份 = 120 微份，刃部 2 份 = 240 微份。

use mw_mod_gear::GearSystem;
use mw_runtime::System;

fn run(s: &mut GearSystem, c: &str) -> Vec<u8> {
    s.command(0, c.as_bytes())
        .unwrap_or_else(|e| panic!("{c}: {e}"))
}

fn num(b: Vec<u8>) -> u32 {
    u32::from_le_bytes(b.try_into().unwrap())
}

fn break_iron_mattocks(s: &mut GearSystem, ids: std::ops::Range<u32>) {
    for id in ids {
        run(s, &format!("later_craft {id} mattock iron wood wood"));
        assert_eq!(num(run(s, &format!("later_use {id} 350"))), 0);
        run(s, &format!("later_dismantle {id}"));
    }
}

#[test]
fn mattock_digs_soft_blocks_only() {
    let mut s = GearSystem::empty();
    run(&mut s, "later_craft 1 mattock iron wood wood");
    // 方块值 10：10000 / 效率 5 = 2000 毫秒；每次挖掘磨损 1。
    assert_eq!(num(run(&mut s, "later_dig 1 dirt 1 10")), 2000);
    assert_eq!(num(run(&mut s, "later_dig 1 wood 2 7")), 1400);
    for bad in [
        "later_dig 1 rock 1 10",
        "later_dig 1 dirt 3 10",
        "later_dig 1 dirt 1 0",
    ] {
        let before = s.save();
        assert!(s.command(0, bad.as_bytes()).is_err(), "{bad}");
        assert_eq!(s.save(), before);
    }
    run(&mut s, "later_craft 2 cleaver iron wood wood");
    assert!(s.command(0, b"later_dig 2 dirt 1 10").is_err());
    let v = &s.snapshot().later.tools.tools;
    assert_eq!((v[0].wear, v[0].efficiency, v[0].durability), (2, 5, 350));
    assert_eq!((v[1].shape.as_str(), v[1].hardness), ("cleaver", 2));
}

#[test]
fn shards_smelt_into_pool_and_cast_blade() {
    let mut s = GearSystem::empty();
    run(&mut s, "later_craft 20 mattock iron wood wood");
    assert!(s.command(0, b"later_dismantle 20").is_err());
    break_iron_mattocks(&mut s, 10..14);
    // 四把铁锄：铁碎片 4、木碎片 8；4 换 1 熔 1 份铁，8 换 2 份木。
    let t = s.snapshot().later.tools;
    assert_eq!(t.shards, vec![("wood".into(), 8), ("iron".into(), 4)]);
    assert_eq!(num(run(&mut s, "shard_smelt iron")), 1);
    assert_eq!(num(run(&mut s, "shard_smelt wood")), 2);
    let t = s.snapshot().later.tools;
    assert_eq!(t.pool, vec![("wood".into(), 240), ("iron".into(), 120)]);
    assert!(t.shards.is_empty());
    // 铸模：无木部件不能压；压出返回 1，重复返回 0。
    assert!(s.command(0, b"mold_press mattock 0").is_err());
    assert_eq!(run(&mut s, "mold_press mattock 1"), vec![1]);
    assert_eq!(run(&mut s, "mold_press mattock 0"), vec![0]);
    // 120 微份不足一个刃部（240）；木不走浇铸；重劈刀没有铸模。
    for bad in [
        "blade_cast iron mattock",
        "blade_cast wood mattock",
        "blade_cast iron cleaver",
    ] {
        assert!(s.command(0, bad.as_bytes()).is_err(), "{bad}");
    }
    assert_eq!(s.snapshot().later.tools.pool[1], ("iron".into(), 120));
    break_iron_mattocks(&mut s, 14..18);
    assert_eq!(num(run(&mut s, "shard_smelt iron")), 1);
    run(&mut s, "blade_cast iron mattock");
    let t = s.snapshot().later.tools;
    assert_eq!(t.pool, vec![("wood".into(), 240)]);
    assert_eq!(t.molds, vec!["mattock".to_string()]);
}

#[test]
fn melee_slot_chest_and_tooltip() {
    let mut s = GearSystem::empty();
    assert_eq!(run(&mut s, "melee_equip sword"), b"");
    assert_eq!(run(&mut s, "melee_equip cleaver"), b"sword");
    assert_eq!(s.snapshot().later.tools.melee.as_deref(), Some("cleaver"));
    run(&mut s, "chest_put base:pattern_mattock");
    run(&mut s, "chest_put base:mold_cleaver");
    assert!(s.command(0, b"chest_put base:blade_mattock_iron").is_err());
    assert!(s.command(0, b"chest_put base:pattern_unknown").is_err());
    assert_eq!(
        s.snapshot().later.tools.chest,
        vec!["base:mold_cleaver", "base:pattern_mattock"]
    );
    // 钢刃、骨柄、木箍：耐久 800 * 90 / 100 + 0 = 720。
    run(&mut s, "later_craft 1 cleaver steel bone wood");
    assert_eq!(
        run(&mut s, "later_tip 1"),
        b"Blade:steel:tough;Handle:bone:light;Binding:wood:;dur=720"
    );
}

#[test]
fn later_state_roundtrips_and_rejects_garbage() {
    let mut s = GearSystem::empty();
    run(&mut s, "later_craft 1 mattock iron wood wood");
    run(&mut s, "later_use 1 12");
    break_iron_mattocks(&mut s, 5..7);
    run(&mut s, "shard_smelt iron");
    run(&mut s, "mold_press cleaver 1");
    run(&mut s, "melee_equip spear");
    run(&mut s, "chest_put base:pattern_cleaver");
    let r = s.restore(s.version(), &s.save()).unwrap();
    assert_eq!(r.snapshot(), s.snapshot());
    assert_eq!(r.save(), s.save());
    assert_eq!(
        r.snapshot().later.tools.shards,
        vec![("wood".into(), 4), ("iron".into(), 2)]
    );
    let mut bad = s.save();
    bad.push(0);
    assert!(s.restore(s.version(), &bad).is_err());
}
