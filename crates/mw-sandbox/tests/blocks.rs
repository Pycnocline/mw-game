//! 不加载任何扩展即可登记完整的建材、照明、制作和储物方块。

use mw_sandbox::blocks::{register_basic_blocks, BUILDING, FURNITURE};
use mw_world::{support_face, BlockDef, BlockId, BlockRegistry, Face, Registry, StateKind};

#[test]
fn standalone_order_textures_and_light_are_stable() {
    let mut reg = Registry::new();
    let mut terrain = BlockDef::solid("base:stone", 1);
    terrain.textures[3] = 7;
    reg.register(terrain).unwrap();
    let ids = register_basic_blocks(&mut reg).unwrap();
    let expected = [
        "planks",
        "panel",
        "glass",
        "torch_north",
        "torch_east",
        "torch_south",
        "torch_west",
        "torch_floor",
        "workbench",
        "furnace",
        "chest",
        "copper_block",
        "iron_block",
        "coal_block",
        "cobble",
    ]
    .map(|name| format!("base:{name}"));
    assert_eq!(ids.len(), expected.len());
    assert_eq!(reg.len(), 2 + ids.len());
    assert_eq!(
        BUILDING
            .names()
            .chain(FURNITURE.names())
            .collect::<Vec<_>>(),
        expected
    );
    for (index, &id) in ids.iter().enumerate() {
        assert_eq!(id, BlockId(index as u32 + 2));
        let def = reg.def(id).unwrap();
        assert_eq!(def.name, expected[index]);
        assert_eq!(def.solid, !(3..=7).contains(&index));
        assert_eq!(def.opaque, !(2..=7).contains(&index));
        assert_eq!(def.usable, (8..11).contains(&index));
        assert_eq!(def.needs_support, (3..=7).contains(&index));
        let textures = match index {
            0 => [8; 6],
            1 => [9; 6],
            2 => [10; 6],
            3..=7 => [11; 6],
            8 => [12, 12, 13, 13, 12, 12],
            9 => [14, 14, 16, 16, 15, 14],
            10 => [17, 17, 19, 19, 18, 17],
            11..=14 => [index as u32 + 9; 6],
            _ => unreachable!(),
        };
        assert_eq!(def.textures, textures, "{}", def.name);
    }
    let faces = [Face::NegZ, Face::PosX, Face::PosZ, Face::NegX, Face::NegY];
    for (&id, face) in ids[3..8].iter().zip(faces) {
        let state = reg.state(id).unwrap();
        assert_eq!(state.kind, StateKind::Mounted);
        assert_eq!(state.first, ids[3]);
        assert_eq!(support_face(&reg, id), face);
        assert_eq!(reg.emission(id), 14);
        assert_eq!(reg.emission_color(id), [0xff, 0xb2, 0x5a]);
    }
    assert_eq!(reg.emission(ids[9]), 8);
    assert_eq!(reg.emission_color(ids[9]), [0xff, 0x9a, 0x4a]);
    let lit = ids.iter().filter(|&&id| reg.emission(id) > 0).map(|&id| {
        let def = reg.def(id).unwrap();
        (def.name.clone(), def.emission, def.emission_color)
    });
    assert!(lit.eq(BUILDING.glow().chain(FURNITURE.glow())));
    assert!(register_basic_blocks(&mut reg).is_err());
    assert_eq!(reg.len(), 2 + ids.len());
}

#[test]
fn groups_resume_after_intervening_slots_and_reject_overflow() {
    let mut reg = Registry::new();
    let building = BUILDING.register(&mut reg).unwrap();
    let extra = reg.register(BlockDef::solid("example:wall", 77)).unwrap();
    let furniture = FURNITURE.register(&mut reg).unwrap();
    assert_eq!(building.last().unwrap().0 + 1, extra.0);
    assert_eq!(extra.0 + 1, furniture[0].0);
    assert_eq!(
        reg.def(furniture[0]).unwrap().textures,
        [78, 78, 79, 79, 78, 78]
    );

    let mut reg = Registry::new();
    reg.register(BlockDef::solid("example:last", u32::MAX))
        .unwrap();
    assert!(register_basic_blocks(&mut reg).is_err());
    assert_eq!(reg.len(), 2);
}
