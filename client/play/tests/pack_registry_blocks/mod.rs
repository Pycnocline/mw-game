//! 方块状态包的直接登记对照：名单与顺序按设计逐个写出，不取自被测实现。

use mw_world::{BlockRegistry, Registry};

pub(crate) fn register(direct: &mut Registry) {
    // 方块状态包：先改关状态的交互与遮挡标志（布帘与摆门不挡路），再按固定顺序在末尾追加“开”状态。
    // 名单与顺序按设计逐个写出，不取自被测实现。
    const DOORS: [&str; 11] = [
        "door_wood",
        "door_steel",
        "hatch_wood",
        "hatch_steel",
        "fence_gate_wood",
        "fence_gate_steel",
        "door_bars",
        "door_sliding",
        "door_shutter",
        "curtain",
        "cleanroom_door",
    ];
    for key in DOORS {
        let id = direct.lookup(&format!("base:{key}")).unwrap();
        direct
            .update(id, |d| {
                d.opaque = false;
                d.usable = true;
                d.solid = key != "curtain";
            })
            .unwrap();
    }
    let saloon = direct.lookup("base:door_saloon").unwrap();
    direct
        .update(saloon, |d| {
            d.opaque = false;
            d.solid = false;
        })
        .unwrap();
    // 家具、奖杯台、走道件与灯具只换标志；名单与是否挡路同样逐个写出。
    for (key, solid) in [
        ("table", true),
        ("dining_table", true),
        ("feast_table", true),
        ("chair", true),
        ("cabinet", true),
        ("tool_rack", true),
        ("display_rack", true),
        ("desk_bell", false),
        ("picture_frame", false),
        ("display_frame", false),
        ("map_frame", false),
        ("trophy_plinth", true),
        ("trophy_plaque", false),
        ("catwalk", true),
        ("catwalk_iron", true),
        ("catwalk_steel", true),
        ("catwalk_titanium", true),
        ("catwalk_wood", true),
        ("catwalk_glass", true),
        ("catwalk_cable", true),
        ("catwalk_rail_iron", true),
        ("catwalk_rail_steel", true),
        ("catwalk_rail_titanium", true),
        ("catwalk_stair_iron", true),
        ("catwalk_stair_steel", true),
        ("catwalk_stair_titanium", true),
        ("floodlight", true),
        ("ceiling_lamp", false),
        ("lamp_post", true),
        ("strip_light", false),
        ("grow_lamp", false),
        ("uv_lamp", false),
    ] {
        let id = direct.lookup(&format!("base:{key}")).unwrap();
        direct
            .update(id, |d| {
                d.opaque = false;
                d.solid = solid;
            })
            .unwrap();
    }
    for key in DOORS {
        let mut def = direct
            .def(direct.lookup(&format!("base:{key}")).unwrap())
            .unwrap()
            .clone();
        def.name = format!("base:{key}_open");
        direct.register(def).unwrap();
    }
    // 实用方块：薄板与贴墙件不再遮挡邻格，门铃可右键使用。
    for (key, usable, solid) in [
        ("lift_pad", false, true),
        ("bounce_pad", false, true),
        ("desk_bell", true, false),
        ("sponge", true, true),
        ("fluid_gauge", true, true),
    ] {
        let id = direct.lookup(&format!("base:{key}")).unwrap();
        direct
            .update(id, |d| {
                // 海绵与显示板仍是整格外形，照常遮挡。
                d.opaque &= key == "sponge" || key == "fluid_gauge";
                d.solid = solid;
                d.usable = usable;
            })
            .unwrap();
    }
    // 小模型方块（树苗、地毯、按钮等）：不挡路、不遮挡。
    for key in mw_mod_blocks::SMALL {
        if let Some(id) = direct.lookup(&format!("base:{key}")) {
            direct
                .update(id, |d| {
                    d.opaque = false;
                    d.solid = false;
                })
                .unwrap();
        }
    }
    // 宝库谜题：先改占位方块的标志，再在末尾追加朝向与通电状态（沿用已改过的定义）。
    use mw_mod_blocks::puzzles as pz;
    for key in pz::WIRES.iter().chain(&pz::CRACKED).chain(&[pz::CROSS]) {
        let id = direct.lookup(&format!("base:{key}")).unwrap();
        let wire = !key.contains("cracked");
        direct
            .update(id, |d| {
                d.usable = true;
                if wire {
                    d.opaque = false;
                    d.solid = false;
                }
            })
            .unwrap();
    }
    // 窗口谜题板可右键开页、生存里拆不掉。
    for (name, _) in pz::site::PUZZLE_BLOCKS {
        let id = direct.lookup(name).unwrap();
        let locked = |d: &mut mw_world::BlockDef| (d.usable, d.break_ms) = (true, u32::MAX);
        direct.update(id, locked).unwrap();
    }
    for key in [pz::SOURCE, pz::LAMP, "vault_lamp_broken"] {
        let id = direct.lookup(&format!("base:{key}")).unwrap();
        direct.update(id, |d| d.opaque = false).unwrap();
    }
    for name in pz::state_blocks() {
        let base = pz::state_base(&name).unwrap();
        let mut def = direct.def(direct.lookup(&base).unwrap()).unwrap().clone();
        if name.ends_with(pz::LAMP_LIT) {
            def.emission = pz::LAMP_LIT_LIGHT;
        }
        def.name = name;
        direct.register(def).unwrap();
    }
    // 湿海绵沿用海绵的定义，不可右键，贴图用自己的槽。
    let mut wet = direct
        .def(direct.lookup("base:sponge").unwrap())
        .unwrap()
        .clone();
    wet.textures = direct
        .texture_slots()
        .solid("base:wet_sponge", mw_world::TextureLayout::Cube)
        .unwrap()
        .textures;
    (wet.name, wet.usable) = ("base:wet_sponge".into(), false);
    direct.register(wet).unwrap();
    mw_packs::camera::register_block(direct).unwrap();
    mw_packs::command_post::register_block(direct).unwrap();
    mw_packs::expedition::register_blocks(direct).unwrap();
    mw_packs::rack::register_block(direct).unwrap();
    mw_packs::vehicle::register_blocks(direct).unwrap();
}
