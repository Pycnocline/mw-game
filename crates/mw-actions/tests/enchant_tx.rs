//! 铭刻附魔原子事务集成测试：铭刻、重调、融合、升阶、拓印、净洗、抽印、ItemData 保留与历练公式。

mod enchantkit;

use enchantkit::{put_enchanted, put_slot, rig, BASIN, FORGE, ME, TABLE};
use mw_actions::enchant::{
    catalyst_item, first_craft_xp, furnace_pickup_xp, mob_kill_xp, preview_at, run_enchant,
    scan_table_resonance, EnchantOp, XpTracker,
};
use mw_enchant::{decode_ench, encode_ench, EnchantData, EnchantEntry};
use mw_items::ItemStack;
use mw_mod_player::commit;

#[test]
fn inscribe_gear_and_blank_scroll_preserve_item_data_and_bump_nonce() {
    let (reg, mut players, mut terrain) = rig(300);
    // 放入共鸣阵触媒（边界内 323 格）以及一个越界触媒。
    terrain.put([4, 2 + 64, 4], "base:archive_shelf");
    terrain.put([5, 64, 0], "base:ore_tungsten");
    let res = scan_table_resonance(&terrain, TABLE);
    assert_eq!(res.total_power, 3);

    // 放入带附加数据的工具 + 空白卷轴 + 各谱系材料。
    let mut pick = ItemStack::new(reg.id("iron_pick").unwrap(), 1);
    pick = reg.with_entry(pick, "tool.wear", Some(vec![7, 0, 0, 0]));
    pick = reg.with_entry(pick, "custom.tag", Some(b"keep".to_vec()));
    let mut core = players.core(ME).unwrap().clone();
    core.survival.inv.set(0, Some(pick));
    players.insert(ME, core, 0);
    put_slot(&mut players, &reg, 1, "blank_scroll", 2);
    put_slot(&mut players, &reg, 2, "fiber", 16);
    put_slot(&mut players, &reg, 3, "quartz", 16);
    put_slot(&mut players, &reg, 4, "coal", 16);
    put_slot(&mut players, &reg, 5, "copper_ingot", 16);

    let (_, offers) = preview_at(&players, ME, &terrain, TABLE, 0, 4242).unwrap();
    let expect_cost = offers[0].xp_cost;
    let expect_cat = catalyst_item(offers[0].catalyst_lineage);
    let before_cat = players
        .core(ME)
        .unwrap()
        .active()
        .inv
        .count(reg.id(expect_cat).unwrap());

    let out = run_enchant(
        &players,
        ME,
        &terrain,
        &EnchantOp::Inscribe {
            table_pos: TABLE,
            slot: 0,
            route_index: 0,
            world_seed: 4242,
        },
        None,
    )
    .unwrap();
    assert_eq!(out.xp_delta, -(expect_cost as i64));
    assert_eq!(out.ench_nonce, 1);
    commit(&mut players, out.stage, 10);

    let after_pick = players.core(ME).unwrap().active().inv.get(0).unwrap();
    assert_eq!(
        reg.entry(after_pick, "tool.wear").unwrap(),
        vec![7, 0, 0, 0]
    );
    assert_eq!(
        reg.entry(after_pick, "custom.tag").unwrap(),
        b"keep".to_vec()
    );
    assert_eq!(
        reg.entry(after_pick, "ench.v1").unwrap(),
        out.resulting_ench.unwrap()
    );
    let after_cat = players
        .core(ME)
        .unwrap()
        .active()
        .inv
        .count(reg.id(expect_cat).unwrap());
    assert_eq!(before_cat - after_cat, offers[0].catalyst_count);

    // 对空白卷轴铭刻：消耗 1 张空白卷轴，产出带 ench.v1 的 inscribed_scroll。
    let scroll_out = run_enchant(
        &players,
        ME,
        &terrain,
        &EnchantOp::Inscribe {
            table_pos: TABLE,
            slot: 1,
            route_index: 0,
            world_seed: 4242,
        },
        None,
    )
    .unwrap();
    commit(&mut players, scroll_out.stage, 20);
    assert_eq!(players.core(ME).unwrap().progress.ench_nonce, 2);
    assert_eq!(
        players.core(ME).unwrap().active().inv.get(1).unwrap().count,
        1
    );
    let scroll_id = reg.id("inscribed_scroll").unwrap();
    let made = players
        .core(ME)
        .unwrap()
        .active()
        .inv
        .slots()
        .iter()
        .flatten()
        .find(|s| s.item == scroll_id)
        .copied()
        .unwrap();
    assert_eq!(
        reg.entry(made, "ench.v1").unwrap(),
        scroll_out.resulting_ench.as_ref().unwrap().as_slice()
    );
    // 空白卷轴铭刻产出直接封顶拓印次数，防二次拓印复制。
    assert_eq!(
        decode_ench(scroll_out.resulting_ench.as_ref().unwrap())
            .unwrap()
            .imprints_used,
        mw_enchant::MAX_IMPRINTS
    );
}

#[test]
fn fuse_upgrade_imprint_extract_cleanse_and_xp_helpers_work() {
    let (reg, mut players, terrain) = rig(500);
    let e1 = EnchantData {
        entries: vec![EnchantEntry::new("quick_hand", 1)],
        ..EnchantData::default()
    };
    put_enchanted(
        &mut players,
        &reg,
        0,
        "iron_pick",
        &e1,
        Some(("custom.k", b"a")),
    );
    put_enchanted(
        &mut players,
        &reg,
        1,
        "iron_pick",
        &e1,
        Some(("custom.k", b"b")),
    );
    put_slot(&mut players, &reg, 2, "quartz", 10);
    put_slot(&mut players, &reg, 3, "blank_scroll", 4);

    // 同级升阶：quick_hand 1 + 1 -> 2，保留两把镐本体与各自 custom.k。
    let up = run_enchant(
        &players,
        ME,
        &terrain,
        &EnchantOp::Upgrade {
            forge_pos: FORGE,
            dst_slot: 0,
            src_slot: 1,
            entry_id: "quick_hand".into(),
        },
        None,
    )
    .unwrap();
    commit(&mut players, up.stage, 10);
    let dst = players.core(ME).unwrap().active().inv.get(0).unwrap();
    let src = players.core(ME).unwrap().active().inv.get(1).unwrap();
    assert_eq!(
        reg.enchant_data(dst)
            .unwrap()
            .unwrap()
            .level_of("quick_hand"),
        Some(2)
    );
    assert_eq!(reg.entry(dst, "custom.k").unwrap(), b"a".to_vec());
    assert_eq!(reg.entry(src, "custom.k").unwrap(), b"b".to_vec());
    assert!(reg.enchant_data(src).unwrap().is_none());

    // 印模拓印两次成功，产出卷轴 imprints_used == 2；第 3 次拒绝。
    for _ in 0..2 {
        let imp = run_enchant(
            &players,
            ME,
            &terrain,
            &EnchantOp::Imprint {
                forge_pos: FORGE,
                src_slot: 0,
                entry_id: "quick_hand".into(),
            },
            None,
        )
        .unwrap();
        let scroll_data = decode_ench(&imp.resulting_ench.unwrap()).unwrap();
        assert_eq!(scroll_data.imprints_used, 2);
        commit(&mut players, imp.stage, 20);
    }
    let xp_before = players.core(ME).unwrap().progress.xp;
    assert!(run_enchant(
        &players,
        ME,
        &terrain,
        &EnchantOp::Imprint {
            forge_pos: FORGE,
            src_slot: 0,
            entry_id: "quick_hand".into(),
        },
        None,
    )
    .is_err());
    assert_eq!(players.core(ME).unwrap().progress.xp, xp_before);

    // 净洗 quick_hand L2 返还 500‰ = 16 xp。
    let cl = run_enchant(
        &players,
        ME,
        &terrain,
        &EnchantOp::Cleanse {
            basin_pos: BASIN,
            slot: 0,
            entry_id: "quick_hand".into(),
        },
        None,
    )
    .unwrap();
    assert_eq!(cl.xp_delta, 16);
    commit(&mut players, cl.stage, 30);
    assert_eq!(players.core(ME).unwrap().progress.xp, xp_before + 16);
    let cleansed = players.core(ME).unwrap().active().inv.get(0).unwrap();
    assert_eq!(
        reg.enchant_data(cleansed).unwrap().unwrap().imprints_used,
        2
    );
    assert_eq!(reg.entry(cleansed, "custom.k").unwrap(), b"a".to_vec());

    // 抽印成卷继承源装备 imprints_used == 2。
    let pick_bytes = encode_ench(&EnchantData {
        imprints_used: 2,
        entries: vec![EnchantEntry::new("fortune_ore", 1)],
        ..EnchantData::default()
    })
    .unwrap();
    put_enchanted(
        &mut players,
        &reg,
        4,
        "iron_pick",
        &decode_ench(&pick_bytes).unwrap(),
        None,
    );
    let ext = run_enchant(
        &players,
        ME,
        &terrain,
        &EnchantOp::Extract {
            basin_pos: BASIN,
            src_slot: 4,
            entry_id: "fortune_ore".into(),
        },
        None,
    )
    .unwrap();
    assert_eq!(
        decode_ench(&ext.resulting_ench.unwrap())
            .unwrap()
            .imprints_used,
        2
    );

    // 历练公式与防刷验证。
    let mut tracker = XpTracker::default();
    assert!(tracker.settle_break([1, 2, 3], 2000, "base:ore_iron") >= 2);
    tracker.mark_placed([1, 2, 3], "base:ore_iron");
    assert_eq!(tracker.settle_break([1, 2, 3], 2000, "base:ore_iron"), 0);
    assert_eq!(
        furnace_pickup_xp("iron_ingot", 4),
        furnace_pickup_xp("iron_ingot", 1) * 4
    );
    assert!(first_craft_xp("inscription_table", &reg) > 0);
    assert!(tracker.claim_first_craft(ME, "inscription_table", &reg) > 0);
    assert_eq!(tracker.claim_first_craft(ME, "inscription_table", &reg), 0);
    assert_eq!(mob_kill_xp(false), 8);
    assert_eq!(mob_kill_xp(true), 25);
}
