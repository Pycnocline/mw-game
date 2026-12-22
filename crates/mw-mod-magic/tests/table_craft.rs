//! 注谐台合成：放材料、稳定度、到齐后出产物、撤下与存档往返。

use mw_magic::Essence;
use mw_mod_magic::InfusionTable;
use mw_runtime::sites::supply_link::Needs;
use mw_runtime::sites::world_link::Stocked;
use mw_runtime::sites::Site;

fn table() -> InfusionTable {
    InfusionTable::place(&["2"]).unwrap()
}

fn edit(t: &mut InfusionTable, op: &str, args: &[&str]) {
    t.edit(op, args).unwrap();
}

#[test]
fn infuses_when_fed_and_puts_the_product_out() {
    let mut t = table();
    for item in ["quartz", "glass", "glass"] {
        edit(&mut t, "store", &[item, "1"]);
    }
    edit(&mut t, "infuse", &["resonance_crystal"]);
    assert!(t.view().items.is_empty());
    assert_eq!(t.view().accepts("glass"), 0);
    assert_eq!(t.view().need(), Some(("tough".to_owned(), 10)));

    edit(&mut t, "fill", &["tough", "10"]);
    assert_eq!(t.view().need(), None);
    t.advance(0, 1000, 0);
    let mut t = InfusionTable::decode(&t.encode()).unwrap();
    assert_eq!(t.view().need(), Some(("cast".to_owned(), 10)));
    edit(&mut t, "fill", &["cast", "10"]);
    t.advance(1000, 2000, 0);
    let v = t.view();
    assert_eq!(v.missing, None);
    assert_eq!(v.stock(), vec![("resonance_crystal".to_owned(), 1)]);
    edit(&mut t, "unload", &["resonance_crystal", "1"]);
    assert!(t.view().stock().is_empty());
    assert_eq!(Essence::Tough.key(), "tough");
}

#[test]
fn refuses_wrong_or_unpaired_layouts_and_clears_back() {
    let mut t = table();
    edit(&mut t, "store", &["quartz", "1"]);
    edit(&mut t, "store", &["glass", "1"]);
    assert!(t.edit("infuse", &["resonance_crystal"]).is_err());
    assert!(t.edit("store", &["coal", "1"]).is_err());
    // 两件合金副材交错放，不成对。
    let mut u = table();
    for item in [
        "ingot_steel",
        "resonance_crystal",
        "glass",
        "resonance_crystal",
        "glass",
    ] {
        edit(&mut u, "store", &[item, "1"]);
    }
    assert!(u.edit("infuse", &["harmony_alloy_ingot"]).is_err());
    assert_eq!(u.view().items.len(), 5);
    let u2 = InfusionTable::decode(&u.encode()).unwrap();
    assert_eq!(u2, u);
    edit(&mut u, "clear", &[]);
    let v = u.view();
    assert!(v.items.is_empty());
    assert_eq!(v.stock().iter().map(|s| s.1).sum::<u64>(), 5);
}
