//! 手持谐导棒的背包改动：装棒头、充谐、修补。

use mw_items::{Catalog, Inventory, ItemStack, ARMOR_WEAR_KEY};
use mw_sandbox::wand::{charge, install, mend, spend, wand, Focus};

const ITEMS: &str = r#"{"items": [
  {"key": "wand_t1", "name": "棒", "category": "material", "max_stack": 1, "color": 0},
  {"key": "wand_focus_mend", "name": "修补", "category": "material", "max_stack": 64, "color": 0},
  {"key": "helmet", "name": "盔", "category": "material", "max_stack": 1, "color": 0}
]}"#;

#[test]
fn install_charge_then_mend() {
    let mut catalog = Catalog::default();
    catalog.append(ITEMS, r#"{"recipes": []}"#).unwrap();
    let (reg, _) = catalog.build().unwrap();
    let id = |k: &str| reg.id(k).unwrap();
    let mut inv = Inventory::new(9);
    inv.set(0, Some(ItemStack::new(id("wand_focus_mend"), 2)));
    inv.set(1, Some(ItemStack::new(id("wand_t1"), 1)));
    let worn = reg.with_entry(
        ItemStack::new(id("helmet"), 1),
        ARMOR_WEAR_KEY,
        Some(15u32.to_le_bytes().to_vec()),
    );
    inv.set(2, Some(worn));

    for e in install(&reg, &inv, 0).expect("装得上") {
        inv.set(e.slot, e.stack);
    }
    assert_eq!(inv.get(0).map(|s| s.count), Some(1));
    // 唯一的棒已经有棒头了。
    assert!(install(&reg, &inv, 0).is_none());
    assert!(mend(&reg, &inv, 1).is_none(), "空棒修不了");

    let (edit, taken) = charge(&reg, &inv, 1, [80, 3, 0, 0]).expect("能充");
    assert_eq!(taken, [50, 3, 0, 0], "一级棒每种最多 50");
    inv.set(edit.slot, edit.stack);
    assert!(charge(&reg, &inv, 1, [9, 0, 0, 0]).is_none(), "满了不取");

    assert!(spend(&reg, &inv, 1, Focus::Grow).is_none(), "不是催长棒头");
    for e in mend(&reg, &inv, 1).expect("有东西可修") {
        inv.set(e.slot, e.stack);
    }
    assert_eq!(reg.armor_wear(inv.get(2).unwrap()), 5);
    let (_, state) = wand(&reg, inv.get(1).unwrap()).unwrap();
    assert_eq!(state.stock, [48, 3, 0, 0]);
}
