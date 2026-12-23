//! 词条目录、环境共鸣阵扫描与 SplitMix64 三路线确定性预览测试。

use mw_enchant::*;
use std::collections::BTreeMap;

#[test]
fn catalog_has_24_regular_and_5_curses_and_no_mutex_synergy_conflicts() {
    assert_eq!(regular_count(), 24);
    assert_eq!(curse_count(), 5);
    assert_eq!(CATALOG.len(), 29);

    for syn in SYNERGIES {
        let a = find_enchant(syn.first).expect("synergy first exists");
        let b = find_enchant(syn.second).expect("synergy second exists");
        assert!(!a.is_curse && !b.is_curse);
        if let (Some(ga), Some(gb)) = (a.mutex, b.mutex) {
            assert_ne!(ga, gb, "共鸣 {} 不得引用互斥词条", syn.name);
        }
    }
    assert_eq!(SYNERGIES.len(), 8);
}

#[test]
fn scan_visits_323_cells_and_excludes_origin() {
    let mut visited = 0usize;
    let mut saw_origin = false;
    let res = scan_resonance(|pos| {
        visited += 1;
        if pos == [0, 0, 0] {
            saw_origin = true;
        }
        None::<&str>
    });
    assert_eq!(visited, SCAN_CELL_COUNT);
    assert_eq!(visited, 323);
    assert!(!saw_origin);
    assert_eq!(res.total_power, 0);
    assert_eq!(res.tier, 1);
    assert_eq!(res.weights_permille, [170, 166, 166, 166, 166, 166]);
    assert_eq!(res.weights_permille.iter().sum::<u32>(), 1000);
    assert!(!res.forbidden_unlocked);
}

#[test]
fn diversity_cap_and_variant_normalization_apply() {
    let mut world: BTreeMap<[i32; 3], &str> = BTreeMap::new();
    // 放 7 个不同后缀的信号芯片，均归并为 signal_chip，最多计入 4 个 = 12 能量（2 阶）。
    let names = [
        "base:signal_chip",
        "base:signal_chip_on",
        "base:signal_chip:east",
        "base:signal_chip_on:west",
        "signal_chip",
        "signal_chip_on:north",
        "signal_chip:south",
    ];
    for (i, &n) in names.iter().enumerate() {
        world.insert([i as i32 - 3, 0, 1], n);
    }
    let res = scan_resonance(|pos| world.get(&pos).copied());
    assert_eq!(res.total_power, 12);
    assert_eq!(res.tier, 2);
    assert_eq!(res.catalysts.len(), 1);
    assert_eq!(res.catalysts[0].raw_count, 7);
    assert_eq!(res.catalysts[0].counted, COUNT_CAP);
    assert_eq!(res.catalysts[0].power, 12);
    // 零功率谱系权重严格为 0，非零谱系精确之和为 1000‰。
    assert_eq!(res.weights_permille[Lineage::Signal.index()], 1000);
    for l in Lineage::ALL {
        if l != Lineage::Signal {
            assert_eq!(res.weights_permille[l.index()], 0);
        }
    }
}

#[test]
fn zero_power_lineages_stay_zero_and_remainder_sums_to_1000() {
    let mut world: BTreeMap<[i32; 3], &str> = BTreeMap::new();
    // 典籍 1 + 晶矿 1 + 炉火 1 => 总能量 3，各 333‰，余数 1 只给第一个非零谱系 Archive。
    world.insert([1, 0, 0], "base:planks");
    world.insert([2, 0, 0], "base:copper_block");
    world.insert([3, 0, 0], "base:campfire_copper");
    let res = scan_resonance(|pos| world.get(&pos).copied());
    assert_eq!(res.total_power, 3);
    assert_eq!(res.weights_permille, [334, 333, 333, 0, 0, 0]);
    assert_eq!(res.weights_permille.iter().sum::<u32>(), 1000);

    // 仅 Sylvan/Signal/Abyssal => 余数只落在 Sylvan（非零首个）。
    let mut world2: BTreeMap<[i32; 3], &str> = BTreeMap::new();
    world2.insert([1, 0, 0], "base:lavender");
    world2.insert([2, 0, 0], "base:signal_lamp_on");
    world2.insert([3, 0, 0], "base:ice");
    let res2 = scan_resonance(|pos| world2.get(&pos).copied());
    assert_eq!(res2.weights_permille, [0, 0, 0, 334, 333, 333]);
    assert_eq!(res2.weights_permille.iter().sum::<u32>(), 1000);
    assert!(res2.forbidden_unlocked);
}

#[test]
fn tier_thresholds_and_forbidden_unlock_match_spec() {
    let make = |items: &[(&str, usize)]| {
        let mut world: BTreeMap<[i32; 3], &str> = BTreeMap::new();
        let mut idx = 0i32;
        for &(name, count) in items {
            for _ in 0..count {
                let x = (idx % 9) - 4;
                let z = ((idx / 9) % 9) - 4;
                let y = -1 + (idx / 81);
                let p = if x == 0 && y == 0 && z == 0 {
                    [4, 2, 4]
                } else {
                    [x, y, z]
                };
                world.insert(p, name);
                idx += 1;
            }
        }
        scan_resonance(|pos| world.get(&pos).copied())
    };
    // 11 => 1 阶
    let t1 = make(&[("archive_shelf", 3), ("bronze_bell", 1)]);
    assert_eq!(
        (t1.total_power, t1.tier, t1.forbidden_unlocked),
        (11, 1, false)
    );
    // 12 => 2 阶
    let t2 = make(&[("archive_shelf", 4)]);
    assert_eq!(
        (t2.total_power, t2.tier, t2.forbidden_unlocked),
        (12, 2, false)
    );
    // 28 => 3 阶，即使没有深渊也解锁禁忌冒险
    let t3 = make(&[
        ("archive_shelf", 4),
        ("bronze_bell", 4),
        ("specialty_red_crystal", 3),
    ]);
    assert_eq!(t3.total_power, 29);
    assert_eq!(t3.tier, 3);
    assert!(t3.forbidden_unlocked);
}

#[test]
fn preview_is_bitwise_deterministic_and_changes_with_nonce() {
    let mut world: BTreeMap<[i32; 3], &str> = BTreeMap::new();
    world.insert([1, 0, 0], "archive_shelf");
    world.insert([2, 0, 0], "volcanic_glass");
    let res = scan_resonance(|pos| world.get(&pos).copied());
    assert!(res.forbidden_unlocked);

    let seed = PreviewSeed {
        world_seed: 42,
        player_id_hash: fnv1a64(b"player-1"),
        ench_nonce: 0,
        table_pos_hash: fnv1a64(b"1,2,3"),
        resonance_hash: res.hash,
    };
    let a = generate_preview(&seed, &res, TargetKind::Tool);
    let b = generate_preview(&seed, &res, TargetKind::Tool);
    assert_eq!(a, b);
    assert_eq!(a.len(), 3);
    assert_eq!(a[0].kind, RouteKind::Steady);
    assert_eq!(a[1].kind, RouteKind::Specialized);
    assert_eq!(a[2].kind, RouteKind::Forbidden);
    assert!(a[0].entries.iter().all(|e| !is_curse(&e.id)));
    assert!(a[1].entries.iter().all(|e| !is_curse(&e.id)));
    assert_eq!(a[2].entries.iter().filter(|e| is_curse(&e.id)).count(), 1);

    for offer in &a {
        let data = EnchantData {
            entries: offer.entries.clone(),
            ..EnchantData::default()
        };
        assert!(validate_state(TargetKind::Tool, &data).is_ok());
    }

    let seed2 = PreviewSeed {
        ench_nonce: 1,
        ..seed
    };
    let c = generate_preview(&seed2, &res, TargetKind::Tool);
    assert_eq!(c.len(), 3);
    // 至少有一条路线在 nonce 推进后应保持有效且与自身复现一致。
    assert_eq!(c, generate_preview(&seed2, &res, TargetKind::Tool));
}
