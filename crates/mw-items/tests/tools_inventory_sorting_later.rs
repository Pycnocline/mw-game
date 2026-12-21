//! 背包整理后期玩法验收：读分片，驱动 `tools_inventory_sorting_later` 公开接口。
//! 期望值由说明列手工推导。

use mw_items::tools_inventory_sorting_later::*;
use mw_items::{Cursor, Grid, Inventory, ItemRegistry, ItemStack, RecipeRegistry};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn reg() -> ItemRegistry {
    ItemRegistry::from_json(
        r#"{"items":[
            {"key":"ingot","name":"Ingot","category":"material"},
            {"key":"block","name":"Block","category":"material"},
            {"key":"dirt","name":"Dirt","category":"material"},
            {"key":"stone","name":"Stone","category":"material"}
        ]}"#,
    )
    .unwrap()
}

fn st(r: &ItemRegistry, k: &str, n: u32) -> Option<ItemStack> {
    Some(ItemStack::new(r.id(k).unwrap(), n))
}

#[test]
fn shard_covers_plan_exactly() {
    let shard: Value = serde_json::from_str(
        &std::fs::read_to_string(format!(
            "{ROOT}/shards/tools-inventory-sorting-later/shard.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["tools-inventory-sorting-later"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let entries = shard["entries"].as_array().unwrap();
    let got: BTreeSet<String> = entries
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(got, want);
    assert_eq!(want.len(), 6);
    assert_eq!(entries.len(), 6, "没有重复条目");
    let compress = entries
        .iter()
        .find(|e| e["id"] == "base:ui_compress_item")
        .unwrap();
    assert_eq!(compress["fields"]["ratio"], 9);
}

fn pair(r: &ItemRegistry) -> Compressible {
    let recipes = RecipeRegistry::from_json(
        r,
        r#"{"recipes":[
            {"id":"block_from_ingots","output":{"item":"block"},
             "shapeless":["ingot","ingot","ingot","ingot","ingot","ingot","ingot","ingot","ingot"]},
            {"id":"mix","output":{"item":"stone"},"shapeless":["dirt","ingot"]}
        ]}"#,
    )
    .unwrap();
    let found = find_compressible(&recipes);
    assert_eq!(found.len(), 1, "混合配方不算压缩对");
    found[0]
}

#[test]
fn compress_nine_ingots_and_reverse_without_loss() {
    let r = reg();
    let p = pair(&r);
    assert_eq!(
        (p.small, p.big, p.ratio),
        (r.id("ingot").unwrap(), r.id("block").unwrap(), 9)
    );
    let mut inv = Inventory::new(3);
    inv.set(0, st(&r, "ingot", 30));
    // 30 个锭：压 3 个块，余 3 个。
    assert_eq!(compress(&r, &mut inv, p), 3);
    assert_eq!(inv.count(p.big), 3);
    assert_eq!(inv.count(p.small), 3);
    // 解开 3 个块：回到 27 + 3 = 30 个锭，总量不变。
    assert_eq!(decompress(&r, &mut inv, p), 3);
    assert_eq!(inv.count(p.big), 0);
    assert_eq!(inv.count(p.small), 30);
}

#[test]
fn decompress_stops_when_full_and_keeps_everything() {
    let r = reg();
    let p = pair(&r);
    let mut inv = Inventory::new(1);
    inv.set(0, st(&r, "block", 2));
    // 单格被块占着，腾不出空间放 9 个锭，解不开，原样保留。
    assert_eq!(decompress(&r, &mut inv, p), 0);
    assert_eq!(inv.get(0), st(&r, "block", 2));
    let mut inv = Inventory::new(1);
    inv.set(0, st(&r, "ingot", 8));
    assert_eq!(compress(&r, &mut inv, p), 0, "不足 9 个不压");
    assert_eq!(inv.get(0), st(&r, "ingot", 8));
}

#[test]
fn sort_profiles_pick_by_kind_then_container() {
    let r = reg();
    let mut sp = SortProfiles::new();
    assert_eq!(sp.rule_for("chest", 7), SortRule::Category);
    sp.set_kind("chest", SortRule::CountDesc);
    sp.set_container(7, SortRule::Name);
    assert_eq!(sp.rule_for("chest", 1), SortRule::CountDesc);
    assert_eq!(sp.rule_for("chest", 7), SortRule::Name);
    assert_eq!(SortProfiles::from_json(&sp.to_json()), sp);
    sp.clear_container(7);
    assert_eq!(sp.rule_for("chest", 7), SortRule::CountDesc);

    let mut inv = Inventory::new(4);
    inv.set(0, st(&r, "stone", 2));
    inv.set(1, st(&r, "dirt", 9));
    inv.set(2, st(&r, "ingot", 5));
    inv.set(3, st(&r, "stone", 1));
    sort_with(&r, &mut inv, 0..4, &[], sp.rule_for("chest", 1));
    // 数量多在前：土 9、锭 5、石 3。
    assert_eq!(inv.get(0), st(&r, "dirt", 9));
    assert_eq!(inv.get(1), st(&r, "ingot", 5));
    assert_eq!(inv.get(2), st(&r, "stone", 3));
    sort_with(&r, &mut inv, 0..4, &[0], SortRule::Name);
    assert_eq!(inv.get(0), st(&r, "dirt", 9), "已锁格不动");
    assert_eq!(inv.get(1), st(&r, "ingot", 5));
    assert_eq!(inv.get(2), st(&r, "stone", 3));
}

#[test]
fn hotkeys_rebind_and_reject_conflict() {
    let mut h = MoveHotkeys::new();
    assert!(h.bind(MoveMode::All, "ctrl+a"));
    assert!(!h.bind(MoveMode::One, "ctrl+a"));
    assert!(h.bind(MoveMode::One, "ctrl+o"));
    assert_eq!(h.action("ctrl+o"), Some(MoveMode::One));
    assert!(h.bind(MoveMode::All, "ctrl+b"), "改绑自己");
    assert_eq!(h.action("ctrl+a"), None);
    h.unbind(MoveMode::All);
    assert_eq!(h.action("ctrl+b"), None);
}

#[test]
fn bulk_move_modes() {
    let r = reg();
    let make = || {
        let mut v = Inventory::new(5);
        v.set(0, st(&r, "stone", 3));
        v.set(1, st(&r, "dirt", 2));
        v.set(2, st(&r, "stone", 4));
        v.set(4, st(&r, "stone", 6));
        v
    };
    let mut from = make();
    let mut to = Inventory::new(4);
    let o = bulk_move(&r, &mut from, 0, &mut to, 0..4, &[2], MoveMode::SameKind);
    assert_eq!((o.moved, to.count(r.id("stone").unwrap())), (9, 9));
    assert_eq!(from.get(2), st(&r, "stone", 4), "已锁不动");

    let mut from = make();
    let mut to = Inventory::new(4);
    assert_eq!(
        bulk_move(&r, &mut from, 0, &mut to, 0..4, &[], MoveMode::All).moved,
        15
    );
    assert!(from.slots().iter().all(Option::is_none));

    let mut from = make();
    let mut to = Inventory::new(4);
    assert_eq!(
        bulk_move(&r, &mut from, 0, &mut to, 0..4, &[], MoveMode::One).moved,
        1
    );
    assert_eq!(from.get(0), st(&r, "stone", 2));

    let mut from = make();
    let mut to = Inventory::new(1);
    let o = bulk_move(&r, &mut from, 1, &mut to, 0..1, &[], MoveMode::Drop);
    assert_eq!(
        (o.moved, o.dropped),
        (0, vec![ItemStack::new(r.id("dirt").unwrap(), 2)])
    );
    assert_eq!(from.get(1), None);

    let mut from = make();
    let mut to = Inventory::new(1);
    to.set(0, st(&r, "dirt", 63));
    let o = bulk_move(&r, &mut from, 1, &mut to, 0..1, &[], MoveMode::All);
    assert_eq!(o.moved, 1, "目标只剩一件空位");
    assert_eq!(from.get(1), st(&r, "dirt", 1));
}

#[test]
fn rotate_grid_cycles_back() {
    let r = reg();
    let mut g = Grid::new(3, 3);
    g.cells.set(0, st(&r, "stone", 1));
    g.cells.set(1, st(&r, "dirt", 2));
    g.cells.set(5, st(&r, "ingot", 3));
    assert!(rotate_grid(&mut g, true));
    // 顺时针：左上(0,0)到右上(2,0)，上中(1,0)到右中(2,1)，右中(2,1)到下中(1,2)。
    assert_eq!(g.cells.get(2), st(&r, "stone", 1));
    assert_eq!(g.cells.get(5), st(&r, "dirt", 2));
    assert_eq!(g.cells.get(7), st(&r, "ingot", 3));
    assert!(rotate_grid(&mut g, false));
    assert_eq!(g.cells.get(0), st(&r, "stone", 1));
    for _ in 0..4 {
        rotate_grid(&mut g, true);
    }
    assert_eq!(g.cells.get(1), st(&r, "dirt", 2));
    assert!(!rotate_grid(&mut Grid::new(3, 2), true));
}

#[test]
fn drag_split_and_collect() {
    let r = reg();
    let mut inv = Inventory::new(4);
    let mut cur = Cursor(st(&r, "stone", 10));
    drag_split(&r, &mut inv, &[0, 1, 2], &mut cur, &[1]);
    assert_eq!(inv.get(0), st(&r, "stone", 5));
    assert_eq!(inv.get(1), None);
    assert_eq!(inv.get(2), st(&r, "stone", 5));
    assert_eq!(cur.0, None);

    let mut inv = Inventory::new(4);
    inv.set(0, st(&r, "stone", 30));
    inv.set(1, st(&r, "dirt", 4));
    inv.set(2, st(&r, "stone", 30));
    inv.set(3, st(&r, "stone", 30));
    let mut cur = Cursor(st(&r, "stone", 10));
    // 光标 10 件，拖过 0、1、2、3：收 30 + 24（凑满 64），格 3 不再收。
    let got = drag_collect(&r, &mut inv, &[0, 1, 2, 3], &mut cur, &[]);
    assert_eq!(got, 54);
    assert_eq!(cur.0, st(&r, "stone", 64));
    assert_eq!(inv.get(1), st(&r, "dirt", 4));
    assert_eq!(inv.get(2), st(&r, "stone", 6));
    assert_eq!(inv.get(3), st(&r, "stone", 30));
    // 光标为空：以路径第一个有物品的格为准，已锁格跳过。
    let mut cur = Cursor(None);
    let got = drag_collect(&r, &mut inv, &[0, 1, 2], &mut cur, &[1]);
    assert_eq!(got, 6);
    assert_eq!(cur.0, st(&r, "stone", 6));
}

#[test]
fn wheel_moves_one_per_notch_both_ways() {
    let r = reg();
    let mut a = Inventory::new(2);
    a.set(0, st(&r, "stone", 3));
    let mut b = Inventory::new(2);
    assert_eq!(wheel_move(&r, &mut a, 0, &mut b, 0..2, &[], 2), 2);
    assert_eq!(a.get(0), st(&r, "stone", 1));
    assert_eq!(b.get(0), st(&r, "stone", 2));
    // 刻度超过存量：只移走剩下的 1 个。
    assert_eq!(wheel_move(&r, &mut a, 0, &mut b, 0..2, &[], 5), 1);
    assert_eq!(a.get(0), None);
    // 反向滚动：从 b 一个个移回 a（先放进 a 的第一个空格）。
    a.set(0, st(&r, "stone", 1));
    assert_eq!(wheel_move(&r, &mut a, 0, &mut b, 0..2, &[], -2), 2);
    assert_eq!(a.get(0), st(&r, "stone", 3));
    assert_eq!(b.get(0), st(&r, "stone", 1));
    // 已锁源格不外移。
    assert_eq!(wheel_move(&r, &mut a, 0, &mut b, 0..2, &[0], 1), 0);
}
