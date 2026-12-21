//! 只读界面数据的玩法验收：覆盖层、阶梯图、流程图、配方填充、用途查询、标签、掉落查询。

use super::{entry, reg};
use mw_items::item::ItemId;
use mw_items::recipe::{Kind, Recipe, RecipeRegistry};
use mw_items::tools_misc::light::WANDERER_MAX_LIGHT;
use mw_items::tools_misc_later_2::lookup::*;
use mw_items::tools_misc_later_2::overlay::*;
use mw_items::{Inventory, ItemStack};
use std::collections::BTreeSet;

fn names<'a>(row: &[&'a LadderEntry]) -> Vec<&'a str> {
    row.iter().map(|x| x.name.as_str()).collect()
}

fn recipe(id: &str, kind: Kind, out: ItemStack) -> Recipe {
    Recipe {
        id: id.into(),
        station: "hand".into(),
        kind,
        output: out,
    }
}

#[test]
fn spawn_overlay_marks_dark_ground() {
    let cells = [
        ((3, 0, 0), 2, true),
        ((0, 0, 0), 3, true),
        ((1, 0, 0), 4, true),  // 亮度 4 高于 3
        ((2, 0, 0), 0, false), // 不是可生成的地面
    ];
    assert_eq!(
        spawn_overlay(&cells, WANDERER_MAX_LIGHT),
        vec![(0, 0, 0), (3, 0, 0)]
    );
}

#[test]
fn tier_ladder_groups_by_tier() {
    let e = |tier, kind, n: &str| LadderEntry {
        tier,
        kind,
        name: n.into(),
    };
    let all = vec![
        e(2, LadderKind::Storage, "chest"),
        e(1, LadderKind::Power, "crank"),
        e(1, LadderKind::Production, "furnace"),
        e(2, LadderKind::Production, "press"),
        e(1, LadderKind::Production, "anvil"),
    ];
    let l = tier_ladder(&all);
    assert_eq!(l.len(), 2);
    assert_eq!(
        (l[0].0, names(&l[0].1)),
        (1, vec!["anvil", "furnace", "crank"])
    );
    assert_eq!((l[1].0, names(&l[1].1)), (2, vec!["press", "chest"]));
    assert_eq!(next_tier_requirements(&all, 1).len(), 2);
    assert!(next_tier_requirements(&all, 2).is_empty());
}

#[test]
fn process_diagram_marks_orphan_byproducts_red() {
    let out = |i, byproduct| StepOutput {
        item: ItemId(i),
        byproduct,
    };
    let consumed = BTreeSet::from([ItemId(3)]);
    let marks = process_marks(&[out(1, false), out(2, true), out(3, true)], &consumed);
    assert_eq!(
        marks,
        vec![
            (ItemId(1), Mark::Normal),
            (ItemId(2), Mark::Red),
            (ItemId(3), Mark::Normal)
        ]
    );
}

#[test]
fn recipe_overlay_fills_and_flags_missing() {
    let r = reg();
    let (stone, wood, plank) = (
        r.id("stone").unwrap(),
        r.id("wood").unwrap(),
        r.id("plank").unwrap(),
    );
    let mut inv = Inventory::new(4);
    inv.set(0, Some(ItemStack::new(stone, 1)));
    inv.set(1, Some(ItemStack::new(wood, 1)));
    let shaped = recipe(
        "s",
        Kind::Shaped {
            w: 2,
            h: 2,
            cells: vec![Some(stone), Some(stone), Some(wood), None],
        },
        ItemStack::new(plank, 1),
    );
    let fills = fill_plan(&shaped, &inv);
    let got: Vec<(ItemId, bool)> = fills.iter().map(|f| (f.item, f.red)).collect();
    assert_eq!(got, vec![(stone, false), (stone, true), (wood, false)]);
    let proc = recipe(
        "p",
        Kind::Process {
            inputs: vec![ItemStack::new(stone, 3), ItemStack::new(wood, 1)],
            time_ms: 1000,
            energy: 0,
        },
        ItemStack::new(plank, 1),
    );
    let fills = fill_plan(&proc, &inv);
    assert_eq!(
        fills.iter().map(|f| (f.need, f.red)).collect::<Vec<_>>(),
        vec![(3, true), (1, false)]
    );
    assert_eq!(
        entry("base:ui_recipe_overlay")["fields"]["missing_cell"],
        "red_frame"
    );
}

#[test]
fn recipe_usage_sorts_unlocked_first() {
    let r = reg();
    let (stone, wood, plank) = (
        r.id("stone").unwrap(),
        r.id("wood").unwrap(),
        r.id("plank").unwrap(),
    );
    let mut rr = RecipeRegistry::default();
    rr.add(recipe(
        "r1",
        Kind::Shapeless(vec![stone, stone]),
        ItemStack::new(plank, 1),
    ))
    .unwrap();
    rr.add(recipe(
        "r2",
        Kind::Shapeless(vec![stone, wood]),
        ItemStack::new(plank, 2),
    ))
    .unwrap();
    rr.add(recipe(
        "r3",
        Kind::Shapeless(vec![stone]),
        ItemStack::new(wood, 1),
    ))
    .unwrap();
    let mut inv = Inventory::new(2);
    inv.set(0, Some(ItemStack::new(stone, 1)));
    inv.set(1, Some(ItemStack::new(wood, 1)));
    // 既有顺序：可做的在前（r2、r3），r1 缺一块石头排最后。
    let plain = usage_sorted(&rr, stone, &inv, &|_| true);
    assert_eq!(
        plain
            .iter()
            .map(|(x, _, _)| x.id.as_str())
            .collect::<Vec<_>>(),
        vec!["r2", "r3", "r1"]
    );
    // 只有 r1 已解锁：r1 提到最前，其余保持原顺序。
    let sorted = usage_sorted(&rr, stone, &inv, &|x| x.id == "r1");
    assert_eq!(
        sorted
            .iter()
            .map(|(x, _, u)| (x.id.as_str(), *u))
            .collect::<Vec<_>>(),
        vec![("r1", true), ("r2", false), ("r3", false)]
    );
    assert!(!sorted[0].1.craftable && sorted[1].1.craftable);
}

#[test]
fn item_tags_and_burn_time() {
    let t = tag_info(&["wood", "fuel", "wood"], Some(480_000)).unwrap();
    assert_eq!(t.tags, vec!["fuel".to_owned(), "wood".to_owned()]);
    assert_eq!(t.burn_seconds(), Some(480));
    assert!(tag_info(&[], None).is_none());
    assert_eq!(tag_info(&[], Some(1500)).unwrap().burn_seconds(), Some(1));
}

#[test]
fn loot_lookup_odds_in_permille() {
    let r = reg();
    let (stone, wood) = (r.id("stone").unwrap(), r.id("wood").unwrap());
    let mut book = LootBook::default();
    book.add(
        LootSource::Mob,
        "boar",
        vec![(ItemStack::new(stone, 1), 1), (ItemStack::new(wood, 2), 3)],
    );
    book.add(
        LootSource::Vault,
        "vault",
        vec![(ItemStack::new(stone, 1), 1); 3],
    );
    let odds = book.odds_permille(LootSource::Mob, "boar").unwrap();
    assert_eq!(
        odds.iter().map(|(_, p)| *p).collect::<Vec<_>>(),
        vec![250, 750]
    );
    assert_eq!(odds[1].0, ItemStack::new(wood, 2));
    let third = book.odds_permille(LootSource::Vault, "vault").unwrap();
    assert!(third.iter().all(|(_, p)| *p == 333), "1000 ÷ 3 向下取整");
    assert!(book.odds_permille(LootSource::RewardBag, "boar").is_none());
    assert_eq!(entry("base:ui_loot_lookup")["fields"]["read_only"], true);
}
