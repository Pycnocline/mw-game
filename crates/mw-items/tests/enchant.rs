//! `ench.v1` 物品附加数据薄接入与 `player.json` 向后兼容测试。

use mw_items::enchant::{EnchantData, EnchantEntry, EnchantError, TargetKind};
use mw_items::save::{
    player_file_from_json, player_file_to_json, player_file_with_progress_from_json,
    player_file_with_progress_to_json,
};
use mw_items::{ItemRegistry, ItemStack, PlayerInv, PlayerProgress};

fn reg() -> ItemRegistry {
    ItemRegistry::from_json(
        r#"{"items":[
            {"key":"stone","name":"石头","category":"block","max_stack":64},
            {"key":"iron_pick","name":"铁镐","category":"tool","max_stack":1,
             "tool":{"kind":"pickaxe","tier":2,"speed_pct":400,"max_durability":250}},
            {"key":"iron_boots","name":"铁靴子","category":"tool","max_stack":1,
             "armor":{"slot":"boots","defense":2,"toughness":1,"knockback_resistance_permille":50,"max_durability":200}},
            {"key":"inscribed_scroll","name":"铭文卷轴","category":"other","max_stack":1}
        ]}"#,
    )
    .unwrap()
}

#[test]
fn ench_v1_rejects_stackables_and_deduplicates_unsorted_entries() {
    let r = reg();
    let stone = ItemStack::new(r.id("stone").unwrap(), 1);
    let pick = ItemStack::new(r.id("iron_pick").unwrap(), 1);
    let boots = ItemStack::new(r.id("iron_boots").unwrap(), 1);
    let scroll = ItemStack::new(r.id("inscribed_scroll").unwrap(), 1);

    assert_eq!(r.enchant_target(pick.item), Some(TargetKind::Tool));
    assert_eq!(r.enchant_target(boots.item), Some(TargetKind::ArmorBoots));
    assert_eq!(r.enchant_target(scroll.item), Some(TargetKind::Scroll));
    assert_eq!(r.enchant_target(stone.item), None);

    let d1 = EnchantData {
        entries: vec![
            EnchantEntry::new("unbreaking", 2),
            EnchantEntry::new("quick_hand", 1),
        ],
        ..EnchantData::default()
    };
    let d2 = EnchantData {
        entries: vec![
            EnchantEntry::new("quick_hand", 1),
            EnchantEntry::new("unbreaking", 2),
        ],
        ..EnchantData::default()
    };
    assert_eq!(
        r.with_enchant(stone, Some(&d1)),
        Err(EnchantError::StackableItemRejected)
    );
    let p1 = r.with_enchant(pick, Some(&d1)).unwrap();
    let p2 = r.with_enchant(pick, Some(&d2)).unwrap();
    assert_eq!(p1.data, p2.data);
    let read_back = r.enchant_data(p1).unwrap().unwrap();
    assert_eq!(read_back.entries[0].id, "quick_hand");
    assert_eq!(read_back.entries[1].id, "unbreaking");
    assert_eq!(r.with_enchant(p1, None).unwrap().data, None);
}

#[test]
fn player_json_backward_compat_and_progress_round_trip() {
    let r = reg();
    let mut survival = PlayerInv::new();
    let pick = ItemStack::new(r.id("iron_pick").unwrap(), 1);
    let data = EnchantData {
        imprints_used: 1,
        entries: vec![EnchantEntry::new("quick_hand", 3)],
        ..EnchantData::default()
    };
    survival
        .inv
        .set(0, Some(r.with_enchant(pick, Some(&data)).unwrap()));
    let creative = PlayerInv::new();

    // 默认进度时不写出 progress 字段，与旧格式逐字一致。
    let legacy = player_file_to_json(&r, "survival", &survival, &creative);
    let default_new = player_file_with_progress_to_json(
        &r,
        "survival",
        &survival,
        &creative,
        PlayerProgress::default(),
    );
    assert_eq!(legacy, default_new);
    assert!(!legacy.contains("\"progress\""));
    let (_, s_back, _, prog_back) = player_file_with_progress_from_json(&r, &legacy).unwrap();
    assert_eq!(prog_back, PlayerProgress::default());
    assert_eq!(
        r.enchant_data(s_back.inv.get(0).unwrap()).unwrap(),
        Some(data.clone())
    );

    // 非零进度往返且旧接口仍可忽略新字段读取。
    let mut prog = PlayerProgress::default();
    prog.award_xp(120);
    assert_eq!(prog.display_level(), 2);
    assert!(!prog.spend_xp(200));
    assert!(prog.spend_xp(35));
    prog.bump_ench_nonce();
    let encoded = player_file_with_progress_to_json(&r, "survival", &survival, &creative, prog);
    assert!(encoded.contains("\"progress\""));
    let (_, _, _, decoded_prog) = player_file_with_progress_from_json(&r, &encoded).unwrap();
    assert_eq!(decoded_prog, prog);
    assert_eq!(
        decoded_prog,
        PlayerProgress {
            xp: 85,
            total_xp_earned: 120,
            ench_nonce: 1,
        }
    );
    assert!(player_file_from_json(&r, &encoded).is_ok());
}
