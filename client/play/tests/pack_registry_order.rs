//! 工厂线与库网经 `mw-packs` 注册表登记后，物品与方块编号必须与历史直接调用的顺序完全一致。
#![cfg(all(feature = "factory", feature = "vault"))]

use mw_items::Catalog;
use mw_runtime::{resolve_packs, ENGINE_VERSION};
use mw_world::{BlockRegistry, Registry};

fn plan() -> mw_runtime::PackPlan {
    // 只取工厂线与库网；农耕等玩法包的顺序另有测试。
    let all: Vec<_> = mw_packs::builtin()
        .manifests()
        .into_iter()
        .filter(|m| !matches!(m.id, "farm" | "husbandry" | "combat"))
        .collect();
    resolve_packs(ENGINE_VERSION, &all).unwrap()
}

fn direct_base() -> Catalog {
    let mut c = Catalog::default();
    mw_sandbox::append_items(&mut c).unwrap();
    mw_content::append_region_items(&mut c).unwrap();
    mw_machine::append_items(&mut c).unwrap();
    mw_vault::append_items(&mut c).unwrap();
    c
}

fn via_base(plan: &mw_runtime::PackPlan) -> Catalog {
    let mut c = Catalog::default();
    mw_sandbox::append_items(&mut c).unwrap();
    mw_packs::builtin().append_items(plan, &mut c).unwrap();
    c
}

#[test]
fn item_order_matches_direct_calls() {
    let mut direct = direct_base();
    let known = direct_base().build().unwrap().0;
    mw_content::shard_items::append_shard_items(
        &mut direct,
        &known,
        mw_content::shard_items::INDUSTRY_GROUPS,
    )
    .unwrap();
    // 终局、魔法的分片物品接在工业分片之后，顺序与注册表一致（终局在前）。
    for groups in [
        mw_content::shard_items::ENDGAME_GROUPS,
        mw_content::shard_items::MAGIC_GROUPS,
    ] {
        mw_content::shard_extra::append_extra_items(&mut direct, &known, groups).unwrap();
        // 终局的机器配方紧跟终局物品，引用刚追加的物品。
        if groups.len() == mw_content::shard_items::ENDGAME_GROUPS.len() {
            mw_content::endgame_recipes::append_endgame_recipes(&mut direct).unwrap();
            mw_content::press_line_items::append_press_line(&mut direct).unwrap();
            mw_content::steelworks_items::append_steelworks(&mut direct).unwrap();
        }
    }

    // 魔法生存配方紧跟魔法分片物品。
    direct
        .append(
            r#"{"items":[]}"#,
            include_str!("../../../crates/mw-packs/data/magic_recipes.json"),
        )
        .unwrap();

    // 方块状态包的探头物品接在全部后期物品之后。
    mw_packs::camera::append_item(&mut direct).unwrap();
    mw_packs::command_post::append_item(&mut direct).unwrap();
    mw_packs::rack::append_items(&mut direct).unwrap();
    mw_packs::vehicle::append_items(&mut direct).unwrap();

    let plan = plan();
    let mut via = via_base(&plan);
    let known = via_base(&plan).build().unwrap().0;
    mw_packs::builtin()
        .append_late_items(&plan, &mut via, &known)
        .unwrap();

    // 同频箱在所有历史分片之后追加，不为其增加配方。
    direct
        .append(
            r#"{"items":[{"key":"freq_chest","name":"同频箱","category":"device","color":3238053}]}"#,
            r#"{"recipes":[]}"#,
        )
        .unwrap();
    let (a, ar) = direct.build().unwrap();
    let (b, br) = via.build().unwrap();
    assert_eq!(a.len(), b.len());
    assert_eq!(ar.all().len(), br.all().len());
    let keys = |r: &mw_items::ItemRegistry| {
        (0..r.len())
            .map(|i| format!("{:?}", r.get(mw_items::ItemId(i as u32))))
            .collect::<Vec<_>>()
    };
    assert_eq!(keys(&a), keys(&b));
}

#[test]
fn block_order_matches_direct_calls() {
    let names = |r: &Registry| {
        (0..r.len())
            .map(|i| format!("{:?}", r.def(mw_world::BlockId(i as u32))))
            .collect::<Vec<_>>()
    };
    let mut direct = Registry::new();
    mw_machine::register_machine_blocks(&mut direct).unwrap();
    mw_vault::register_vault_blocks(&mut direct).unwrap();
    for n in mw_mod_structure::KILN_BLOCKS {
        direct.register(mw_world::BlockDef::solid(n, 0)).unwrap();
    }
    mw_content::shard_blocks::register_shell_blocks(&mut direct).unwrap();
    mw_content::shard_blocks::register_glow_twins(&mut direct).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut direct).unwrap();
    mw_content::shard_extra::register_extra_blocks(
        &mut direct,
        mw_content::shard_items::ENDGAME_GROUPS,
    )
    .unwrap();
    mw_content::shard_extra::register_extra_blocks(
        &mut direct,
        mw_content::shard_items::MAGIC_GROUPS,
    )
    .unwrap();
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
    ] {
        let id = direct.lookup(&format!("base:{key}")).unwrap();
        direct
            .update(id, |d| {
                d.opaque = false;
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
    mw_packs::camera::register_block(&mut direct).unwrap();
    mw_packs::command_post::register_block(&mut direct).unwrap();
    mw_packs::expedition::register_blocks(&mut direct).unwrap();
    mw_packs::rack::register_block(&mut direct).unwrap();
    mw_packs::vehicle::register_blocks(&mut direct).unwrap();

    use mw_packs::BlockStage::*;
    let (reg, plan) = (mw_packs::builtin(), plan());
    let mut via = Registry::new();
    reg.register_blocks_at(&plan, Foundation, &mut via).unwrap();
    reg.register_blocks_at(&plan, Structures, &mut via).unwrap();
    reg.register_blocks_at(&plan, Packs, &mut via).unwrap();
    reg.register_blocks_at(&plan, Tail, &mut via).unwrap();
    let mut chest = direct
        .texture_slots()
        .solid("base:freq_chest", mw_world::TextureLayout::Faced)
        .unwrap();
    chest.usable = true;
    direct.register(chest).unwrap();
    assert_eq!(names(&direct), names(&via));
}

#[test]
fn only_planned_packs_contribute() {
    let reg = mw_packs::builtin();
    let empty = resolve_packs(ENGINE_VERSION, &[]).unwrap();
    let mut blocks = Registry::new();
    let base = blocks.len();
    reg.register_blocks_at(&empty, mw_packs::BlockStage::Foundation, &mut blocks)
        .unwrap();
    assert_eq!(blocks.len(), base);
}
