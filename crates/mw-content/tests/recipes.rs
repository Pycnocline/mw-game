//! 完整物品表的合成匹配与反查。

use mw_content::default_items;
use mw_items::lookup::{availability, how_to_make, used_for};
use mw_items::{Grid, Inventory, ItemStack};

fn put(g: &mut Grid, r: &mw_items::ItemRegistry, cells: &[(usize, &str)]) {
    for &(i, k) in cells {
        g.cells.set(i, Some(ItemStack::new(r.id(k).unwrap(), 1)));
    }
}

#[test]
fn shapeless_ignores_order_but_needs_exact_multiset() {
    let (r, rec) = default_items().unwrap();
    let mut g = Grid::new(3, 3);
    put(
        &mut g,
        &r,
        &[(8, "glass"), (0, "wire"), (4, "iron_ingot"), (2, "wire")],
    );
    assert_eq!(g.find(&rec).unwrap().id, "circuit");
    g.cells
        .set(5, Some(ItemStack::new(r.id("sand").unwrap(), 1)));
    assert!(g.find(&rec).is_none());
}

#[test]
fn workbench_recipes_are_rejected_in_2x2_grid() {
    let (r, rec) = default_items().unwrap();
    let cases = [
        ("kiln_brick", ["cobble", "sand", "sand", "cobble"]),
        ("labeler", ["iron_ingot", "circuit", "", "iron_plate"]),
        ("flow_tool", ["iron_ingot", "gear", "", "iron_plate"]),
        ("circuit", ["iron_ingot", "wire", "wire", "glass"]),
    ];
    for (id, cells) in cases {
        let mut small = Grid::new(2, 2);
        let mut large = Grid::new(3, 3);
        for (i, item) in cells.into_iter().enumerate() {
            if !item.is_empty() {
                put(&mut small, &r, &[(i, item)]);
                put(&mut large, &r, &[((i / 2) * 3 + i % 2, item)]);
            }
        }
        assert!(small.find(&rec).is_none(), "{id} rejected in 2x2");
        assert_eq!(large.find(&rec).unwrap().id, id, "{id} matches in 3x3");
    }
}

#[test]
fn lookup_ranks_craftable_first_and_reports_missing() {
    let (r, rec) = default_items().unwrap();
    let mut inv = Inventory::new(9);
    inv.set(0, Some(ItemStack::new(r.id("iron_ingot").unwrap(), 2)));
    let gear = r.id("gear").unwrap();
    let list = how_to_make(&rec, gear, &inv);
    assert_eq!(list[0].0.id, "press_gear");
    assert!(list[0].1.craftable);
    assert!(!list[1].1.craftable);
    assert_eq!(
        list[1].1.missing,
        vec![ItemStack::new(r.id("iron_ingot").unwrap(), 2)]
    );
    let pick_uses = used_for(&rec, r.id("stick").unwrap(), &inv);
    assert!(pick_uses.iter().any(|(x, _)| x.id == "iron_pick"));
    assert!(availability(rec.get("furnace").unwrap(), &inv).missing[0].count == 8);
}
