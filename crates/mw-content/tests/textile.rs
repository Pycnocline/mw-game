#[test]
fn work_clothes_are_wearable_and_every_cluster_crushes() {
    let (items, recipes) = mw_content::default_items().expect("物品表");
    for name in ["work_jacket_t1", "work_hood_t1"] {
        let id = items.id(name).expect(name);
        let stack = mw_items::ItemStack::new(id, 1);
        assert!(items.armor_durability(stack).is_some(), "{name}");
    }
    let text = format!("{recipes:?}");
    for ore in [
        "iron", "copper", "tin", "zinc", "nickel", "gold", "lead", "silver",
    ] {
        let id = format!("shardm_crush_ore_cluster_{ore}");
        assert!(text.contains(&id), "{id}");
    }
}
