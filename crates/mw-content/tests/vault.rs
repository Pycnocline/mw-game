//! 库网物品与配方的全表集成检查。

use mw_content::default_items;
use mw_items::Kind;

#[test]
fn vault_content_is_complete_and_wired() {
    let (items, recipes) = default_items().unwrap();
    let vault: Vec<_> = items
        .ids()
        .filter(|&i| items.get(i).key.starts_with("vault_"))
        .collect();
    assert!(vault.len() >= 150, "{} vault items", vault.len());
    // Every machine named as a station exists as an item, so players can build it.
    for r in recipes.all().iter().filter(|r| r.id.starts_with("vault_")) {
        if !["hand", "workbench", "furnace", "press"].contains(&r.station.as_str()) {
            assert!(
                items.id(&r.station).is_some(),
                "{} uses unknown station {}",
                r.id,
                r.station
            );
        }
    }
    // The creative disk is never craftable and ores are raw.
    for key in [
        "vault_disk_creative",
        "vault_ore_resonite",
        "vault_ore_resonite_charged",
    ] {
        assert!(recipes.makers(items.id(key).unwrap()).is_empty(), "{key}");
    }
}

#[test]
fn storage_tiers_climb_by_one_part_each() {
    let (items, recipes) = default_items().unwrap();
    let id = |k: &str| items.id(k).unwrap();
    for (stem, tiers) in [("cell", 4), ("tank", 4), ("region", 3)] {
        for n in 2..=tiers {
            let part = format!("vault_part_{stem}_{n}");
            let lower = id(&format!("vault_part_{stem}_{}", n - 1));
            let made = recipes.makers(id(&part));
            assert_eq!(made.len(), 1, "{part}");
            let Kind::Shapeless(list) = &made[0].kind else {
                panic!("{part} is shapeless")
            };
            assert_eq!(
                list.iter().filter(|&&i| i == lower).count(),
                3,
                "{part} takes 3 of the tier below"
            );
        }
    }
    for (disk, part) in [
        ("vault_disk_3", "vault_part_cell_3"),
        ("vault_disk_fluid_2", "vault_part_tank_2"),
        ("vault_disk_region_1", "vault_part_region_1"),
    ] {
        let r = &recipes.makers(id(disk))[0];
        let needs: Vec<_> = r.ingredients().iter().map(|s| s.item).collect();
        assert!(
            needs.contains(&id(part)) && needs.contains(&id("vault_cell_shell")),
            "{disk}"
        );
    }
}

#[test]
fn processors_are_printed_in_the_stamper_from_boards() {
    let (items, recipes) = default_items().unwrap();
    for kind in ["path", "count", "orch"] {
        let proc = items.id(&format!("vault_proc_{kind}")).unwrap();
        let r = &recipes.makers(proc)[0];
        assert_eq!(r.station, "vault_stamper");
        let board = items.id(&format!("vault_circuit_{kind}")).unwrap();
        assert!(r.ingredients().iter().any(|s| s.item == board));
    }
}
