//! 分片版本 4 的合成格编码：两份都空时仍写版本 3 且字节不变，非空时写版本 4 并在末尾追加格；
//! 期望字节按 `grid_wire` 的格式手推，不从被测函数取值。

use crate::codec::{decode, encode};
use crate::{Mode, PlayerState};
use mw_items::{ItemRegistry, ItemStack};
use mw_session::PlayerId;

fn items() -> ItemRegistry {
    ItemRegistry::from_json(
        r#"{"items":[{"key":"stone","name":"石","category":"material","max_stack":16}]}"#,
    )
    .unwrap()
}

fn state() -> PlayerState {
    PlayerState {
        player: PlayerId(7),
        revision: 2,
        position: [1.0, 2.0, 3.0],
        yaw: 0.0,
        pitch: 0.0,
        respawn: None,
        mode: Mode::Survival,
        survival: mw_items::PlayerInv::new(),
        creative: mw_items::PlayerInv::new(),
        health: 20,
        air_ms: 0,
        diet: Vec::new(),
        dimension: crate::MAIN_DIMENSION.to_owned(),
        at: Vec::new(),
        progress: mw_items::PlayerProgress::default(),
    }
}

/// 一份合成格的字节：`u32` 格数 9，然后每格一个物品堆（空格是长度为 0 的键）。
fn empty_grid() -> Vec<u8> {
    let mut out = 9u32.to_le_bytes().to_vec();
    out.extend([0u8; 9 * 4]);
    out
}

#[test]
fn empty_grids_keep_version_3_and_filled_grids_append_a_tail_in_version_4() {
    let reg = items();
    let mut s = state();
    let v3 = encode(&reg, 1, &s).unwrap();
    // 头：键 `MWPL`（4 字节长度加 4 字节），其后是 `u32` 版本。
    assert_eq!(&v3[..8], &[4, 0, 0, 0, b'M', b'W', b'P', b'L']);
    assert_eq!(&v3[8..12], &3u32.to_le_bytes());

    s.survival
        .grid
        .set(0, Some(ItemStack::new(reg.id("stone").unwrap(), 3)));
    let v4 = encode(&reg, 1, &s).unwrap();
    assert_eq!(&v4[8..12], &4u32.to_le_bytes());
    // 除版本号外，前面的字节与版本 3 逐字相同；后面是两份合成格。
    assert_eq!(&v4[..8], &v3[..8]);
    assert_eq!(&v4[12..v3.len()], &v3[12..]);
    let mut tail = 9u32.to_le_bytes().to_vec();
    // 第 0 格：键 "stone"（长度 5），件数 3，附加数据 0 项。
    tail.extend([
        5, 0, 0, 0, b's', b't', b'o', b'n', b'e', 3, 0, 0, 0, 0, 0, 0, 0,
    ]);
    tail.extend([0u8; 8 * 4]);
    tail.extend(empty_grid());
    assert_eq!(&v4[v3.len()..], tail.as_slice());

    assert_eq!(decode(&reg, 1, &v4).unwrap(), s);
    assert!(decode(&reg, 1, &v3)
        .unwrap()
        .survival
        .grid
        .slots()
        .iter()
        .all(Option::is_none));
}

#[test]
fn creative_grid_round_trips_and_malformed_tails_are_rejected() {
    let reg = items();
    let mut s = state();
    s.creative
        .grid
        .set(8, Some(ItemStack::new(reg.id("stone").unwrap(), 16)));
    let bytes = encode(&reg, 1, &s).unwrap();
    assert_eq!(decode(&reg, 1, &bytes).unwrap(), s);
    // 少一个字节、多一个字节，都拒绝。
    assert!(decode(&reg, 1, &bytes[..bytes.len() - 1]).is_err());
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(decode(&reg, 1, &extra).is_err());
    // 超过堆叠上限的格内物品被拒绝（16 个以上）。
    s.creative
        .grid
        .set(8, Some(ItemStack::new(reg.id("stone").unwrap(), 17)));
    assert!(encode(&reg, 1, &s).is_err());
}

#[test]
fn armor_shard_v5_and_inv_wire_round_trip_with_backward_compat() {
    let reg = ItemRegistry::from_json(
        r#"{"items":[
            {"key":"stone","name":"石头","category":"block","max_stack":64},
            {"key":"iron_helmet","name":"铁头盔","category":"tool","max_stack":1,
             "armor":{"slot":"head","defense":2,"toughness":1,"knockback_resistance_permille":50,"max_durability":20}}
        ]}"#,
    )
    .unwrap();
    let helm = reg
        .damage_armor(ItemStack::new(reg.id("iron_helmet").unwrap(), 1), 6)
        .unwrap();

    // 空护甲时分片保持 v3，可读回空护甲。
    let mut s = state();
    let v3 = encode(&reg, 1, &s).unwrap();
    assert_eq!(u32::from_le_bytes(v3[8..12].try_into().unwrap()), 3);

    // 仅护甲非空：分片升级 v5，且 inv_wire 只带护甲尾段。
    s.survival.armor.set(0, Some(helm));
    let v5 = encode(&reg, 1, &s).unwrap();
    assert_eq!(u32::from_le_bytes(v5[8..12].try_into().unwrap()), 5);
    assert_eq!(decode(&reg, 1, &v5).unwrap(), s);
    let wire_armor = crate::encode_inv(&reg, &s.survival).unwrap();
    assert_eq!(crate::decode_inv(&reg, &wire_armor).unwrap(), s.survival);

    // 合成格 + 护甲均非空：inv_wire 双尾段可读回。
    s.survival
        .grid
        .set(0, Some(ItemStack::new(reg.id("stone").unwrap(), 2)));
    let wire_both = crate::encode_inv(&reg, &s.survival).unwrap();
    assert_eq!(crate::decode_inv(&reg, &wire_both).unwrap(), s.survival);
}

#[test]
fn progress_shard_v6_and_inv_wire_with_ench_v1_round_trip() {
    let reg = ItemRegistry::from_json(
        r#"{"items":[
            {"key":"iron_pick","name":"铁镐","category":"tool","max_stack":1,
             "tool":{"kind":"pickaxe","tier":2,"speed_pct":400,"max_durability":250}}
        ]}"#,
    )
    .unwrap();
    let ench = mw_items::enchant::EnchantData {
        imprints_used: 1,
        entries: vec![
            mw_items::enchant::EnchantEntry::new("quick_hand", 3),
            mw_items::enchant::EnchantEntry::new("unbreaking", 2),
        ],
        ..mw_items::enchant::EnchantData::default()
    };
    let pick = reg
        .with_enchant(ItemStack::new(reg.id("iron_pick").unwrap(), 1), Some(&ench))
        .unwrap();

    // 默认进度仍写 v3，读回为全零。
    let mut s = state();
    s.survival.inv.set(0, Some(pick));
    let v3 = encode(&reg, 1, &s).unwrap();
    assert_eq!(u32::from_le_bytes(v3[8..12].try_into().unwrap()), 3);
    assert_eq!(
        decode(&reg, 1, &v3).unwrap().progress,
        mw_items::PlayerProgress::default()
    );

    // inv_wire 无损传输物品上的 ench.v1 字节（不包含 PlayerProgress）。
    let wire = crate::encode_inv(&reg, &s.survival).unwrap();
    let back_inv = crate::decode_inv(&reg, &wire).unwrap();
    assert_eq!(
        reg.enchant_data(back_inv.inv.get(0).unwrap()).unwrap(),
        Some(ench.clone())
    );

    // 非零进度升级至 v6，尾段 24 字节精确往返。
    s.progress = mw_items::PlayerProgress {
        xp: 42,
        total_xp_earned: 130,
        ench_nonce: 7,
    };
    let v6 = encode(&reg, 1, &s).unwrap();
    assert_eq!(u32::from_le_bytes(v6[8..12].try_into().unwrap()), 6);
    let back = decode(&reg, 1, &v6).unwrap();
    assert_eq!(back, s);
    assert_eq!(
        reg.enchant_data(back.survival.inv.get(0).unwrap()).unwrap(),
        Some(ench)
    );
}
