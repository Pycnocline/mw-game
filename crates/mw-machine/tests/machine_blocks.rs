//! 默认资源包的方块名、纹理槽与发光属性。

use mw_machine::{machine_block_names, register_machine_blocks};
use mw_world::{BlockDef, BlockRegistry, Registry};

#[test]
fn every_name_is_a_pack_block() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/packs/default/blocks.json"
    );
    let pack = std::fs::read_to_string(path).unwrap();
    let missing: Vec<_> = machine_block_names()
        .filter(|n| !pack.contains(&format!("\"{n}\"")))
        .collect();
    assert!(missing.is_empty(), "not in the pack: {missing:?}");
}

#[test]
fn machines_are_usable_and_slots_never_collide_with_terrain() {
    let mut reg = Registry::new();
    // A stand-in terrain block already holding slots 1 to 3.
    let mut stone = BlockDef::solid("base:stone", 1);
    stone.textures = [1, 1, 2, 3, 1, 1];
    reg.register(stone).unwrap();
    let ids = register_machine_blocks(&mut reg).unwrap();
    assert!(
        register_machine_blocks(&mut reg).is_err(),
        "names are unique"
    );
    for name in [
        "generator",
        "press",
        "crusher",
        "assembler",
        "warehouse",
        "battery",
        "chest",
    ] {
        assert!(
            reg.is_usable(reg.lookup(&format!("base:{name}")).unwrap()),
            "{name}"
        );
    }
    assert!(!reg.is_usable(reg.lookup("base:planks").unwrap()));
    assert!(!reg.is_opaque(reg.lookup("base:cable").unwrap()));
    assert!(!reg.is_solid(reg.lookup("base:torch_floor").unwrap()));
    let g = reg
        .def(reg.lookup("base:generator").unwrap())
        .unwrap()
        .textures;
    assert!(
        g[4] != g[0] && g[2] != g[0] && g[4] != g[2],
        "front, side and top differ"
    );
    for id in ids {
        assert!(
            reg.def(id).unwrap().textures.iter().all(|t| *t > 3),
            "slot reused"
        );
    }
}

#[test]
fn glowing_blocks_match_the_pack_light_entries() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/packs/default/blocks.json"
    );
    let pack = std::fs::read_to_string(path).unwrap();
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    for (name, level, [r, g, b]) in mw_machine::machine_block_glow() {
        let at = pack.find(&format!("\"{name}\"")).expect("block in pack");
        let rest = &pack[at..];
        let entry = &rest[..rest[1..].find("\"base:").map_or(rest.len(), |n| n + 1)];
        assert!(
            entry.contains(&format!("\"level\": {level}")),
            "{name} level"
        );
        assert!(
            entry.contains(&format!("\"#{r:02x}{g:02x}{b:02x}\"")),
            "{name} colour"
        );
        let id = reg.lookup(&name).unwrap();
        assert_eq!(reg.emission(id), level);
        assert_eq!(reg.emission_color(id), [r, g, b]);
    }
    let plain = reg.lookup("base:chest").unwrap();
    assert_eq!(reg.emission(plain), 0);
}
