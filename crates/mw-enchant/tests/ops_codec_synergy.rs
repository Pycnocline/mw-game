//! 费用公式、互斥/容量、拓印防重置、祛魔容量回退、8 组共鸣、编码兼容与外部加值测试。

use mw_enchant::*;

fn ench(imprints_used: u8, entries: &[(&str, u8)]) -> EnchantData {
    let mut d = EnchantData {
        imprints_used,
        entries: entries
            .iter()
            .map(|&(id, lv)| EnchantEntry::new(id, lv))
            .collect(),
        ..EnchantData::default()
    };
    d.sort_entries();
    d
}

#[test]
fn cost_and_refund_formulas_match_spec() {
    assert_eq!(cost_inscribe(1), (15, 1));
    assert_eq!(cost_inscribe(2), (35, 2));
    assert_eq!(cost_inscribe(3), (60, 3));
    assert_eq!(cost_reroll(), (10, "quartz", 1));
    assert_eq!(cost_transfer(1), 18);
    assert_eq!(cost_transfer(3), 30);
    assert_eq!(cost_upgrade(1), 35);
    assert_eq!(cost_upgrade(2), 50);
    assert_eq!(cost_imprint(1), 45);
    assert_eq!(cost_imprint(3), 75);
    assert_eq!(refund_cleanse(1), 8);
    assert_eq!(refund_cleanse(2), 16);
    assert_eq!(refund_cleanse(3), 26);
    assert_eq!(cost_purify_curse(), 15);
    assert_eq!(cost_extract_scroll(), 12);
}

#[test]
fn mutex_capacity_and_unstable_rollback_protection() {
    // drop_mode 三选一互斥
    let drop_conflict = ench(0, &[("auto_smelt", 1), ("silk_shape", 1)]);
    assert!(matches!(
        validate_state(TargetKind::Tool, &drop_conflict),
        Err(EnchantError::MutexConflict {
            group: MutexGroup::DropMode,
            ..
        })
    ));
    // mine_shape 二选一互斥
    let shape_conflict = ench(0, &[("vein_chain", 1), ("area_work", 1)]);
    assert!(matches!(
        validate_state(TargetKind::Tool, &shape_conflict),
        Err(EnchantError::MutexConflict {
            group: MutexGroup::MineShape,
            ..
        })
    ));
    // 禁忌上限 1
    let two_curses = ench(0, &[("curse_overheat", 1), ("curse_greed", 1)]);
    assert!(matches!(
        validate_state(TargetKind::Tool, &two_curses),
        Err(EnchantError::EntryLimitExceeded { curse: true })
    ));
    // 工具基础容量 4，含 curse_unstable 后容许 5
    let over_base = ench(
        0,
        &[("vein_chain", 1), ("soul_anchor", 1), ("quick_hand", 1)],
    );
    assert!(matches!(
        validate_state(TargetKind::Tool, &over_base),
        Err(EnchantError::CapacityExceeded { used: 5, limit: 4 })
    ));
    let with_unstable = ench(
        0,
        &[
            ("curse_unstable", 1),
            ("vein_chain", 1),
            ("soul_anchor", 1),
            ("quick_hand", 1),
        ],
    );
    assert!(validate_state(TargetKind::Tool, &with_unstable).is_ok());
    // 超容时净化或抽印 curse_unstable 必须拒绝
    assert!(matches!(
        plan_cleanse(TargetKind::Tool, &with_unstable, "curse_unstable"),
        Err(EnchantError::CapacityRollback {
            used: 5,
            base_limit: 4
        })
    ));
    assert!(matches!(
        plan_extract(TargetKind::Tool, &with_unstable, "curse_unstable"),
        Err(EnchantError::CapacityRollback {
            used: 5,
            base_limit: 4
        })
    ));
    // 先净洗掉 1 点容量后即可正常净化 curse_unstable
    let c1 = plan_cleanse(TargetKind::Tool, &with_unstable, "quick_hand").unwrap();
    assert_eq!(c1.xp_refund, 8);
    assert_eq!(c1.xp_cost, 0);
    let c2 = plan_cleanse(TargetKind::Tool, &c1.result, "curse_unstable").unwrap();
    assert_eq!(c2.xp_cost, 15);
    assert_eq!(c2.xp_refund, 0);
    assert!(!c2.result.contains("curse_unstable"));
}

#[test]
fn imprint_limit_and_max_inheritance_prevent_reset_and_dupe() {
    let base = ench(0, &[("quick_hand", 2)]);
    let p1 = plan_imprint(&base, "quick_hand").unwrap();
    assert_eq!(p1.src_result.imprints_used, 1);
    assert_eq!(p1.scroll.imprints_used, 2);
    assert_eq!(p1.xp_cost, 60);
    // 产出的卷轴不可再次拓印
    assert_eq!(
        plan_imprint(&p1.scroll, "quick_hand"),
        Err(EnchantError::ImprintLimitReached)
    );
    // 原装备第 2 次拓印成功，第 3 次拒绝
    let p2 = plan_imprint(&p1.src_result, "quick_hand").unwrap();
    assert_eq!(p2.src_result.imprints_used, 2);
    assert_eq!(
        plan_imprint(&p2.src_result, "quick_hand"),
        Err(EnchantError::ImprintLimitReached)
    );
    // 转移/升阶防重置：dst(0) 吸收 src(2) -> imprints_used = 2
    let fresh = ench(0, &[("unbreaking", 1)]);
    let t = plan_transfer(TargetKind::Tool, &fresh, &p2.scroll, "quick_hand").unwrap();
    assert_eq!(t.dst_result.imprints_used, 2);
    assert_eq!(t.xp_cost, 24);
    // 同级升阶也继承 max(dst, src)
    let up_dst = ench(0, &[("quick_hand", 2)]);
    let up = plan_upgrade(TargetKind::Tool, &up_dst, &p2.scroll, "quick_hand").unwrap();
    assert_eq!(up.new_level, 3);
    assert_eq!(up.dst_result.imprints_used, 2);
    assert_eq!(up.xp_cost, 50);
    // 抽印保留源装备的 imprints_used == 2
    let ex = plan_extract(TargetKind::Tool, &p2.src_result, "quick_hand").unwrap();
    assert_eq!(ex.scroll.imprints_used, 2);
    assert!(!ex.src_result.contains("quick_hand"));
}

#[test]
fn all_eight_synergies_activate_correctly() {
    let pairs = [
        (SynergyId::MoltenMagnet, ("auto_smelt", "magnet_pull")),
        (SynergyId::VeinSilk, ("vein_chain", "silk_shape")),
        (SynergyId::FrostMagma, ("frost_stride", "magma_walk")),
        (SynergyId::WindGlide, ("gale_step", "feather_drop")),
        (SynergyId::EchoDash, ("echo_strike", "kinetic_dash")),
        (SynergyId::ThornShock, ("thorn_shell", "shock_ward")),
        (SynergyId::EarthMend, ("dig_mend", "soul_anchor")),
        (SynergyId::ArtisanBeat, ("area_work", "quick_hand")),
    ];
    for (syn, (a, b)) in pairs {
        let d = ench(0, &[(a, 1), (b, 1)]);
        assert!(has_synergy(&active_synergies(&d.entries), syn), "{syn:?}");
    }
    // 跨部位护甲共鸣：胸甲反震 + 护腿荆棘
    let chest = ench(0, &[("shock_ward", 1)]);
    let legs = ench(0, &[("thorn_shell", 1)]);
    assert!(has_synergy(
        &active_synergies_across(&[&chest.entries, &legs.entries]),
        SynergyId::ThornShock
    ));
    // 非跨部位共鸣不得跨装备凑齐
    let t1 = ench(0, &[("auto_smelt", 1)]);
    let t2 = ench(0, &[("magnet_pull", 1)]);
    assert!(!has_synergy(
        &active_synergies_across(&[&t1.entries, &t2.entries]),
        SynergyId::MoltenMagnet
    ));
}

#[test]
fn codec_round_trips_unknown_ids_and_future_version_bytes() {
    // 未知词条 ID 原样保留，汇总效果时跳过
    let mixed = ench(1, &[("quick_hand", 2), ("zz_future_rune", 4)]);
    let bytes = encode_ench(&mixed).unwrap();
    let back = decode_ench(&bytes).unwrap();
    assert_eq!(back, mixed);
    assert!(validate_state(TargetKind::Tool, &back).is_ok());
    assert_eq!(summarize_tool(&back).speed_bonus_permille, 350);

    // 乱序输入编码后与升序完全一致，利于 ItemData 去重
    let unsorted = EnchantData {
        version: 1,
        imprints_used: 0,
        entries: vec![
            EnchantEntry::new("unbreaking", 2),
            EnchantEntry::new("quick_hand", 1),
        ],
        trailing: Vec::new(),
    };
    let sorted = ench(0, &[("quick_hand", 1), ("unbreaking", 2)]);
    assert_eq!(
        encode_ench(&unsorted).unwrap(),
        encode_ench(&sorted).unwrap()
    );

    // 更高版本尾字节原样保留
    let future = vec![2u8, 1u8, 0xDE, 0xAD, 0xBE, 0xEF];
    let decoded_future = decode_ench(&future).unwrap();
    assert_eq!(decoded_future.version, 2);
    assert_eq!(encode_ench(&decoded_future).unwrap(), future);
    assert_eq!(summarize_tool(&decoded_future), ToolEnchantMod::default());
}

#[test]
fn hysteresis_and_external_bonus_hook_and_caps_work() {
    // 低于 200‰ 暂停，恢复至 499‰ 仍暂停，达 500‰ 恢复激活
    assert!(is_enchant_active(200, false, true));
    assert!(!is_enchant_active(199, false, true));
    assert!(!is_enchant_active(499, true, true));
    assert!(is_enchant_active(500, true, true));
    assert!(is_enchant_active(10, true, false));

    let tool_data = ench(
        0,
        &[("vein_chain", 3), ("silk_shape", 1), ("curse_overheat", 1)],
    );
    // 基础 12 + 整脉剥离 2 + 炙脉狂涌 2 = 16（全局硬上限）
    let tmod = summarize_tool(&tool_data);
    assert_eq!(tmod.vein_chain_limit, 16);
    assert_eq!(tmod.speed_bonus_permille, 400);

    let view = EnchantView {
        tool: tmod,
        weapon: summarize_weapon(&ench(0, &[("echo_strike", 2), ("kinetic_dash", 1)])),
        armor: summarize_armor(&ench(0, &[("frost_stride", 1), ("magma_walk", 1)])),
    };
    assert_eq!(view.weapon.echo_damage_permille, 650);
    assert_eq!(view.armor.magma_reduction_permille, 1000);

    let boosted = apply_external_bonuses(
        view,
        ExternalBonuses {
            speed_bonus_permille: 150,
            extra_vein_chain: 5,
            armor_bonus: 3,
            damage_bonus_permille: 200,
        },
    );
    assert_eq!(boosted.tool.speed_bonus_permille, 550);
    assert_eq!(boosted.tool.vein_chain_limit, MAX_VEIN_CHAIN);
    assert_eq!(boosted.armor.armor_bonus, 3);
    assert_eq!(boosted.weapon.damage_bonus_permille, 200);
}
