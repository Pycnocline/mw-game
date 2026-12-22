//! 外域方块的登记：名称齐全、与默认材质包一一对应、自发光与不可破坏设置正确。

use mw_world::{BlockRegistry, Registry, UNBREAKABLE};
use mw_worldgen::Palette;

fn palette() -> (Registry, Palette) {
    let mut reg = Registry::new();
    let p = Palette::register(&mut reg).unwrap();
    (reg, p)
}

#[test]
fn all_outer_blocks_are_registered_and_in_the_default_pack() {
    let (_, p) = palette();
    let names = p.outer.names();
    assert_eq!(names.len(), 45 + 4 + 1); // 远外域钨矿与矿根 4 种，再加遗迹档案柜
    let pack = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/packs/default/blocks.json"
    ))
    .unwrap();
    for n in names {
        assert!(
            pack.contains(&format!("\"base:{n}\"")),
            "材质包缺少 base:{n}"
        );
    }
}

#[test]
fn lookup_and_light_follow_the_pack() {
    let (reg, p) = palette();
    let door = p.outer.block("ruin_door_t3").unwrap();
    assert_eq!(reg.def(door).unwrap().emission, 11);
    let core = p.outer.block("realm_gate_core").unwrap();
    assert_eq!(reg.def(core).unwrap().emission, 5);
    assert_eq!(reg.def(core).unwrap().break_ms, UNBREAKABLE);
    assert_eq!(
        reg.def(p.outer.block("ruin_brick").unwrap())
            .unwrap()
            .emission,
        0
    );
    assert!(p.outer.block("ruin_chest").is_none());
}
