use super::builtin;

/// 无窗口宿主过去手抄的“模块标识 → 包标识”表，独立列举作为核对依据。
#[cfg(feature = "all")]
const HISTORIC_MODULES: &[(&str, &str)] = &[
    ("base:power", "power"),
    ("base:block_power", "power"),
    ("base:machine", "machine"),
    ("base:structure", "structure"),
    ("base:logistics", "logistics"),
    ("base:vault", "vault"),
    ("base:fluidfield", "fluidfield"),
    ("base:drops", "drops"),
    ("base:diet", "diet"),
    ("base:farm", "farm"),
    ("base:thermal", "thermal"),
    ("base:gridstore", "gridstore"),
    ("base:reactor", "reactor"),
    ("base:research", "research"),
    ("base:claims", "claims"),
    ("base:survey", "survey"),
    ("base:worldext", "worldext"),
    ("base:waypoints", "waypoints"),
    ("base:settle", "settle"),
    ("base:husbandry", "husbandry"),
    ("base:culture", "culture"),
    ("base:gates", "gates"),
    ("base:combat", "combat"),
    ("base:magic", "magic"),
    ("base:endgame", "endgame"),
    ("base:automation", "automation"),
    ("base:gear", "gear"),
    ("base:economy", "economy"),
    ("base:chronicle", "chronicle"),
];

#[test]
fn registered_ids_are_unique() {
    let ids: Vec<_> = builtin().manifests().iter().map(|m| m.id).collect();
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(ids.len(), sorted.len());
}

#[cfg(all(feature = "farm", feature = "husbandry", feature = "combat"))]
#[test]
fn order_matches_the_persisted_append_order() {
    let ids: Vec<_> = builtin().manifests().iter().map(|m| m.id).collect();
    // 工厂线与库网（旧版“机器、库网在前”）先于玩法包；玩法包内部按农耕、畜牧、战斗追加。
    let at = |id: &str| ids.iter().position(|i| *i == id).unwrap();
    assert!(at("farm") < at("husbandry") && at("husbandry") < at("combat"));
    #[cfg(feature = "vault")]
    assert!(at("machine") < at("vault") && at("vault") < at("farm"));
}

#[cfg(all(feature = "husbandry", feature = "combat"))]
#[test]
fn actor_kinds_keep_the_persisted_registration_order() {
    let reg = builtin();
    let plan = mw_runtime::resolve_packs(mw_runtime::ENGINE_VERSION, &reg.manifests()).unwrap();
    let kinds: Vec<_> = reg.actor_kinds(&plan).iter().map(|k| k.kind).collect();
    assert_eq!(
        kinds,
        [
            "base:animal_dairy",
            "base:animal_fowl",
            "base:animal_fleece",
            "base:mob_wanderer",
            "base:mob_wanderer_ranged",
            "base:mob_shocker",
            "base:mob_blinker",
            "base:fauna_work_hound"
        ]
    );
    let none = mw_runtime::resolve_packs(mw_runtime::ENGINE_VERSION, &[]).unwrap();
    assert!(reg.actor_kinds(&none).is_empty());
}

#[cfg(feature = "farm")]
#[test]
fn farm_is_registered_under_the_persisted_id() {
    assert!(builtin().get("farm").is_some());
}

#[cfg(feature = "all")]
#[test]
fn every_module_id_resolves_to_its_historic_pack() {
    let registry = builtin();
    for (module, pack) in HISTORIC_MODULES {
        let got = registry.by_module(module).map(|m| m.id);
        assert_eq!(got, Some(*pack), "{module}");
    }
    assert!(registry.by_module("base:nothing").is_none());
}

/// 存档只记 (包标识, 版本)。这些值是已写入旧档的历史取值，不能变。
#[cfg(feature = "all")]
#[test]
fn persisted_pack_records_keep_their_ids_and_versions() {
    use mw_runtime::{resolve_packs, SavedPacks, ENGINE_VERSION};
    let plan = resolve_packs(ENGINE_VERSION, &builtin().manifests()).unwrap();
    for id in [
        "combat",
        "farm",
        "fluidfield",
        "husbandry",
        "logistics",
        "machine",
        "power",
        "structure",
        "vault",
    ] {
        let m = plan.get(id).unwrap_or_else(|| panic!("缺少 {id}"));
        assert_eq!(m.version, ENGINE_VERSION, "{id}");
        assert_eq!(m.engine_min, ENGINE_VERSION, "{id}");
    }
    let saved = SavedPacks::from_plan(&plan);
    let again = saved.merge_with_plan(&plan);
    assert_eq!(saved, again);
}

/// 关状态沿用占位编号，开状态紧跟旧占位。同频箱只能在全部旧状态之后追加。
#[cfg(all(feature = "blocks", feature = "factory"))]
#[test]
fn open_variants_are_appended_after_every_placeholder() {
    use mw_world::{BlockRegistry, Registry};
    let reg = builtin();
    let plan = mw_runtime::resolve_packs(mw_runtime::ENGINE_VERSION, &reg.manifests()).unwrap();
    let mut with = Registry::new();
    reg.register_blocks_at(&plan, crate::BlockStage::Tail, &mut with)
        .unwrap();
    let end = with.lookup("base:freq_chest").unwrap().0 as usize;
    assert_eq!(end + 1, with.len());
    assert_eq!(crate::register_frequency_chest(&mut with).unwrap(), 0);
    let names = mw_mod_blocks::open_blocks();
    // 依次是谜题状态方块、湿海绵、监控探头与监控屏、指挥台与工程仓、废城地图方块、通用机柜、载具部件，“开”状态在它们之前。
    let len = with.len()
        - mw_mod_blocks::puzzles::state_blocks().len()
        - 1 // 湿海绵
        - usize::from(mw_mod_camera::FACINGS)
        - usize::from(mw_world::StateKind::Facing4.variants()) // 监控屏
        - 2 // 指挥台与工程仓
        - crate::expedition::BLOCKS.len()
        - usize::from(mw_world::StateKind::Facing4.variants())
        - crate::vehicle::IDS;
    for (i, name) in names.iter().enumerate() {
        let id = with.lookup(name).unwrap_or_else(|| panic!("缺少 {name}"));
        assert_eq!(
            id.0 as usize,
            len - 1 - names.len() + i,
            "{name} 在同频箱之前的原有编号不能移动"
        );
    }
    let closed = with.lookup("base:door_wood").unwrap();
    assert!(with.is_usable(closed) && !with.is_opaque(closed) && with.is_solid(closed));
    let curtain = with.lookup("base:curtain").unwrap();
    assert!(!with.is_solid(curtain), "布帘不挡路");
    let open = with.lookup("base:door_wood_open").unwrap();
    assert!(with.is_solid(open) && !with.is_opaque(open));
}

/// 世界扩展包只在计划里有它时才登记后期方块，登记在方块表末尾，已有编号不变。
#[cfg(feature = "worldext")]
#[test]
fn worldext_declares_its_late_blocks_at_the_tail() {
    use super::super::registry::BlockStage;
    use mw_runtime::{resolve_packs, ENGINE_VERSION};
    use mw_world::{BlockDef, BlockRegistry, Registry};
    let reg = builtin();
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:first", 1)).unwrap();
    let none = resolve_packs(ENGINE_VERSION, &[]).unwrap();
    reg.register_blocks_at(&none, BlockStage::Tail, &mut blocks)
        .unwrap();
    assert_eq!(blocks.len(), 2); // 空气加 first：没有计划就没有新方块。
    let only: Vec<_> = reg
        .manifests()
        .into_iter()
        .filter(|m| m.id == "worldext")
        .collect();
    let plan = resolve_packs(ENGINE_VERSION, &only).unwrap();
    reg.register_blocks_at(&plan, BlockStage::Tail, &mut blocks)
        .unwrap();
    // 世界后期四组共 36 个方块（见 mw-content 的 worldext_groups 测试），按表顺序接在 first 之后。
    assert_eq!(blocks.len(), 2 + 36);
    assert_eq!(blocks.lookup("base:first").map(|b| b.0), Some(1));
    assert_eq!(blocks.lookup("base:hardpan").map(|b| b.0), Some(2));
    assert!(blocks.lookup("base:mud").is_some());
    assert!(blocks.lookup("base:outcrop_titanium").is_some());
}

#[cfg(feature = "husbandry")]
#[test]
fn husbandry_append_items_dedups_fleece() {
    use mw_items::Catalog;
    let reg = builtin();
    let only: Vec<_> = reg
        .manifests()
        .into_iter()
        .filter(|m| m.id == "husbandry")
        .collect();
    let plan = mw_runtime::resolve_packs(mw_runtime::ENGINE_VERSION, &only).unwrap();

    // 物品表尚无 fleece（但有基础材料与 fiber）：应补上 fleece 与 fleece_to_fiber。
    let mut fresh = Catalog::default();
    fresh
        .append(
            r#"{"items":[
                {"key":"fiber","name":"纤维","category":"material","max_stack":64,"color":1},
                {"key":"plank","name":"木板","category":"material","max_stack":64,"color":2},
                {"key":"stick","name":"木棍","category":"material","max_stack":64,"color":3},
                {"key":"roast_meat","name":"烤肉","category":"material","max_stack":64,"color":4}
            ]}"#,
            r#"{"recipes":[]}"#,
        )
        .unwrap();
    reg.append_items(&plan, &mut fresh).unwrap();
    let (items, recipes) = fresh.build().unwrap();
    assert!(items.id("fleece").is_some());
    assert!(recipes.all().iter().any(|r| r.id == "fleece_to_fiber"));

    // 物品表已有 fleece 与 fiber：不报重名错误，且追加 fleece_to_fiber 配方。
    let mut pre = Catalog::default();
    pre.append(
        r#"{"items":[
            {"key":"fiber","name":"纤维","category":"material","max_stack":64,"color":1},
            {"key":"plank","name":"木板","category":"material","max_stack":64,"color":2},
            {"key":"stick","name":"木棍","category":"material","max_stack":64,"color":3},
            {"key":"roast_meat","name":"烤肉","category":"material","max_stack":64,"color":4},
            {"key":"fleece","name":"绒毛","category":"material","max_stack":64,"color":5}
        ]}"#,
        r#"{"recipes":[]}"#,
    )
    .unwrap();
    reg.append_items(&plan, &mut pre).unwrap();
    let (items, recipes) = pre.build().unwrap();
    assert!(items.id("fleece").is_some());
    assert!(recipes.all().iter().any(|r| r.id == "fleece_to_fiber"));
}
