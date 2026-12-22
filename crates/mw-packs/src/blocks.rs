//! 方块状态包的内容声明：把门、活板、栅栏门、卷帘与布帘的占位整格方块换成可开合的薄板，另把家具、奖杯台、走道件与灯具换成真实外形，
//! 并在末尾追加“开”状态方块。关状态沿用占位阶段的编号，已有编号不变；形状由资源包的 `parts` 给出。

use crate::registry::{BlockStage, PackContent};
use mw_items::{Catalog, DataError, ItemRegistry};
use mw_mod_blocks::{find, has_collision, open_name, Phase, OPENABLES, SALOON_KEY, SHAPED, SMALL};
use mw_mod_blocks::{puzzles, utility};
use mw_world::{BlockRegistry, Registry, TextureLayout};

/// 方块状态包。
pub(crate) struct Blocks;

impl PackContent for Blocks {
    fn register_blocks_at(&self, stage: BlockStage, registry: &mut Registry) -> Result<(), String> {
        if stage != BlockStage::Tail {
            return Ok(());
        }
        // 先改关状态：不再遮挡邻格、可右键使用；布帘不挡路。
        for o in OPENABLES {
            let Some(id) = registry.lookup(&format!("base:{}", o.key)) else {
                continue;
            };
            let solid = has_collision(&o);
            registry.update(id, |d| {
                d.opaque = false;
                d.usable = true;
                d.solid = solid;
            })?;
        }
        // 半高摆门没有状态，也不挡路，只改外形。
        if let Some(id) = registry.lookup(&format!("base:{SALOON_KEY}")) {
            registry.update(id, |d| {
                d.opaque = false;
                d.solid = false;
            })?;
        }
        // 家具、奖杯台、走道件与灯具只换外形：不再遮挡邻格，贴墙件与吸顶灯不挡路。
        for sh in SHAPED {
            let Some(id) = registry.lookup(&format!("base:{}", sh.key)) else {
                continue;
            };
            registry.update(id, |d| {
                d.opaque = false;
                d.solid = sh.solid;
            })?;
        }
        // 树苗、地毯、按钮、拉杆与压力板是小模型，都不挡路。
        for key in SMALL {
            let Some(id) = registry.lookup(&format!("base:{key}")) else {
                continue;
            };
            registry.update(id, |d| {
                d.opaque = false;
                d.solid = false;
            })?;
        }
        // 再在末尾追加“开”状态：纹理槽与关状态相同。
        for o in OPENABLES {
            let Some(closed) = registry
                .lookup(&format!("base:{}", o.key))
                .and_then(|id| registry.def(id).cloned())
            else {
                continue;
            };
            let name = open_name(o.key);
            if registry.lookup(&name).is_some() {
                continue;
            }
            debug_assert_eq!(find(&name).map(|(_, p)| p), Some(Phase::Open));
            let mut def = closed;
            def.name = name;
            registry.register(def)?;
        }
        register_utility(registry)?;
        register_puzzles(registry)?;
        register_wet_sponge(registry)?;
        crate::camera::register_block(registry)?;
        crate::command_post::register_block(registry)?;
        crate::expedition::register_blocks(registry)?;
        crate::rack::register_block(registry)?;
        crate::vehicle::register_blocks(registry)
    }

    fn append_late_items(
        &self,
        catalog: &mut Catalog,
        _known: &ItemRegistry,
    ) -> Result<(), DataError> {
        crate::camera::append_item(catalog)?;
        append_wet_sponge(catalog)?;
        crate::command_post::append_item(catalog)?;
        crate::rack::append_items(catalog)?;
        crate::vehicle::append_items(catalog)
    }

    fn finish_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        crate::vehicle::eras::finish(catalog)
    }
}

/// 湿海绵物品与熔炉烘干配方（耗时待平衡）。
fn append_wet_sponge(catalog: &mut Catalog) -> Result<(), DataError> {
    let items = r#"{"items": [{"key": "wet_sponge", "name": "湿海绵", "category": "block",
        "max_stack": 64, "color": 9474120}]}"#;
    let recipes = r#"{"recipes": [{"id": "dry_sponge", "station": "furnace",
        "inputs": [{"item": "wet_sponge", "count": 1}], "time_ms": 4000, "energy": 0,
        "output": {"item": "sponge", "count": 1}}]}"#;
    catalog.append(items, recipes)
}

/// 宝库谜题：导线与裂纹表面可右键使用，导线块与灯换成真实外形，末尾追加朝向与通电状态。
fn register_puzzles(registry: &mut Registry) -> Result<(), String> {
    let usable = puzzles::WIRES
        .iter()
        .chain(&puzzles::CRACKED)
        .chain(&[puzzles::CROSS]);
    for key in usable {
        let Some(id) = registry.lookup(&format!("base:{key}")) else {
            continue;
        };
        let wire = !key.contains("cracked");
        registry.update(id, |d| {
            d.usable = true;
            if wire {
                d.opaque = false;
                d.solid = false;
            }
        })?;
    }
    // 窗口谜题板右键开页；生存里拆不掉，免得拆了重放反复领奖励。
    for (name, _) in puzzles::site::PUZZLE_BLOCKS {
        if let Some(id) = registry.lookup(name) {
            registry.update(id, |d| {
                d.usable = true;
                d.break_ms = mw_world::UNBREAKABLE;
            })?;
        }
    }
    for key in [puzzles::SOURCE, puzzles::LAMP, "vault_lamp_broken"] {
        if let Some(id) = registry.lookup(&format!("base:{key}")) {
            registry.update(id, |d| d.opaque = false)?;
        }
    }
    for name in puzzles::state_blocks() {
        if registry.lookup(&name).is_some() {
            continue;
        }
        // 朝向变体沿用对应导线的占位定义，通电灯沿用未通电灯。
        let base = puzzles::state_base(&name).unwrap_or_default();
        let Some(mut def) = registry
            .lookup(&base)
            .and_then(|id| registry.def(id).cloned())
        else {
            continue;
        };
        if name.ends_with(puzzles::LAMP_LIT) {
            def.emission = puzzles::LAMP_LIT_LIGHT;
        }
        def.name = name;
        registry.register(def)?;
    }
    Ok(())
}

/// 湿海绵：末尾追加的方块，沿用海绵的定义，贴图用自己的槽。
fn register_wet_sponge(registry: &mut Registry) -> Result<(), String> {
    let name = format!("base:{}", utility::WET_SPONGE);
    let dry = registry
        .lookup(&format!("base:{}", utility::SPONGE))
        .and_then(|id| registry.def(id).cloned());
    if let (None, Some(mut def)) = (registry.lookup(&name), dry) {
        def.textures = registry
            .texture_slots()
            .solid(&name, TextureLayout::Cube)?
            .textures;
        def.name = name;
        def.usable = false;
        registry.register(def)?;
    }
    Ok(())
}

/// 实用方块：升降台与弹跳垫是踩得上去的薄板，门铃可右键使用。
fn register_utility(registry: &mut Registry) -> Result<(), String> {
    for (key, usable, solid) in [
        (utility::LIFT_PAD, false, true),
        (utility::BOUNCE_PAD, false, true),
        (utility::DESK_BELL, true, false),
        (utility::SPONGE, true, true),
        (utility::FLUID_GAUGE, true, true),
    ] {
        if let Some(id) = registry.lookup(&format!("base:{key}")) {
            registry.update(id, |d| {
                // 海绵与显示板仍是整格外形，照常遮挡。
                d.opaque &= key == utility::SPONGE || key == utility::FLUID_GAUGE;
                d.solid = solid;
                d.usable = usable;
            })?;
        }
    }
    Ok(())
}
