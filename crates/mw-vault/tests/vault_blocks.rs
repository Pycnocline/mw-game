//! 库网方块、同名物品与资源包的对应关系。

use mw_vault::{register_vault_blocks, vault_block_names};
use mw_world::{BlockDef, BlockRegistry, Registry};

fn terrain() -> Registry {
    let mut reg = Registry::new();
    let mut stone = BlockDef::solid("base:stone", 1);
    stone.textures = [1, 1, 2, 3, 1, 1];
    reg.register(stone).unwrap();
    reg
}

#[test]
fn every_name_is_a_pack_block_and_an_item() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let pack = std::fs::read_to_string(format!("{root}/assets/packs/default/blocks.json")).unwrap();
    let items = include_str!("../data/vault_items.json");
    for name in vault_block_names() {
        assert!(
            pack.contains(&format!("\"{name}\"")),
            "not in the pack: {name}"
        );
        let key = name.strip_prefix("base:").unwrap();
        // 染色线缆用没染色的那件物品。
        let key = mw_vault::channels::line_color(key).map_or(key, |(base, _)| base);
        assert!(items.contains(&format!("\"{key}\"")), "no item: {key}");
    }
}

#[test]
fn names_are_unique_and_slots_continue_after_terrain() {
    let mut reg = terrain();
    let ids = register_vault_blocks(&mut reg).unwrap();
    assert!(register_vault_blocks(&mut reg).is_err(), "names are unique");
    assert_eq!(ids.len(), vault_block_names().count());
    assert!(ids.len() >= 80);
    for id in &ids {
        let def = reg.def(*id).unwrap();
        assert!(def.name.starts_with("base:vault_"));
        assert!(
            def.textures.iter().all(|&t| t >= 4),
            "{} reuses a terrain slot",
            def.name
        );
    }
}

#[test]
fn devices_are_usable_and_connectors_never_hide_neighbours() {
    let mut reg = terrain();
    register_vault_blocks(&mut reg).unwrap();
    for name in [
        "rack",
        "term",
        "port_in",
        "assembler",
        "tunnel_item",
        "wireless_point",
    ] {
        let id = reg.lookup(&format!("base:vault_{name}")).unwrap();
        assert!(reg.is_usable(id) && reg.is_opaque(id), "{name}");
    }
    for name in ["line_light", "line_trunk", "glass"] {
        let id = reg.lookup(&format!("base:vault_{name}")).unwrap();
        assert!(reg.is_solid(id) && !reg.is_opaque(id), "{name}");
    }
    let lamp = reg.lookup("base:vault_crystal_lamp").unwrap();
    assert_eq!(reg.emission(lamp), 14);
}
