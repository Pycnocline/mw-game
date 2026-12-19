//! 资源包的三维模型接进方块表和贴图槽位。

use mw_scene::voxel::{models::Models, slots::TextureSlots, world_mesh::block_slots};
use mw_world::{BlockRegistry, Registry, Shape};

/// 默认资源包中属于 `factory` 特性的多盒模型名称（已排序，便于二分查找）。
const FACTORY_MODELS: &[&str] = &[
    "base:assembler",
    "base:battery",
    "base:cable",
    "base:cable_t0",
    "base:cable_t1",
    "base:cable_t2",
    "base:cable_t3",
    "base:cable_t4",
    "base:cable_t5",
    "base:cable_t6",
    "base:cable_t7",
    "base:cooler_t2",
    "base:cooling_rack",
    "base:crusher",
    "base:electrolyzer_t1",
    "base:fluid_pipe",
    "base:fluid_pipe_t0",
    "base:fluid_pipe_t1",
    "base:fluid_pipe_t2",
    "base:fluid_pipe_t3",
    "base:fluid_pipe_t4",
    "base:fluid_pipe_t5",
    "base:fluid_pipe_t6",
    "base:fluid_pipe_t7",
    "base:former_t1",
    "base:fractionator_t2",
    "base:fractionator_t3",
    "base:generator",
    "base:kiln_ctrl",
    "base:lathe_t1",
    "base:pipe",
    "base:pipe_t0",
    "base:pipe_t1",
    "base:pipe_t2",
    "base:pipe_t3",
    "base:pipe_t4",
    "base:pipe_t5",
    "base:pipe_t6",
    "base:pipe_t7",
    "base:press",
    "base:smelting_furnace_t1",
    "base:solar_panel_t1",
    "base:still_t1",
    "base:warehouse",
    "base:water_pump_t1",
    "base:wire",
    "base:wire_drawer_t1",
];

/// 默认资源包中属于 `vault` 特性的多盒模型名称（已排序，便于二分查找）。
const VAULT_MODELS: &[&str] = &["base:vault_line_light", "base:vault_line_trunk"];

/// 过滤掉因可选玩法包未启用而预期缺失的模型名，保留真实缺失的模型名。
pub(crate) fn unknown_models(
    unknown: Vec<String>,
    factory_enabled: bool,
    vault_enabled: bool,
) -> Vec<String> {
    unknown
        .into_iter()
        .filter(|name| {
            let skip_factory =
                !factory_enabled && FACTORY_MODELS.binary_search(&name.as_str()).is_ok();
            let skip_vault = !vault_enabled && VAULT_MODELS.binary_search(&name.as_str()).is_ok();
            !(skip_factory || skip_vault)
        })
        .collect()
}

/// 把模型形状填进同名方块。资源包里有、方块表里没有的名称跳过（返回给调用方记日志）。
pub fn apply(registry: &mut Registry, models: &Models) -> Result<Vec<String>, String> {
    let mut unknown = Vec::new();
    for (name, shape) in &models.shapes {
        match registry.lookup(name) {
            Some(id) => registry.set_shape(id, Shape::Parts(shape.clone()))?,
            None => unknown.push(name.clone()),
        }
    }
    Ok(unknown)
}

/// 方块贴图和模型贴图合在一起分配驻留槽位。
pub fn slots(registry: &Registry, models: &Models) -> Result<TextureSlots, String> {
    TextureSlots::from_blocks_and(&block_slots(registry), models.textures().map(|t| t.0))
}

/// 管线方块的连接组：同组的互相连接。电缆 0，物品管 1，流体管 2。
pub fn conduit_group(name: &str) -> u8 {
    if name.contains("fluid_pipe") {
        2
    } else {
        u8::from(name.contains("pipe"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_items::Category;
    use mw_scene::voxel::parts_spec::Templates;
    use std::collections::BTreeSet;

    fn pack_models() -> Models {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/packs/default/");
        let read = |f: &str| std::fs::read_to_string(format!("{dir}{f}")).unwrap();
        let templates = Templates::parse(&read("models/templates.json")).unwrap();
        Models::from_pack(&templates, &read("blocks.json"), &conduit_group).unwrap()
    }

    #[test]
    fn optional_model_lists_are_sorted_and_suppress_only_disabled_packs() {
        assert!(FACTORY_MODELS.windows(2).all(|w| w[0] < w[1]));
        assert!(VAULT_MODELS.windows(2).all(|w| w[0] < w[1]));
        let sample = vec![
            "base:press".to_string(),
            "base:kiln_ctrl".to_string(),
            "base:vault_line_light".to_string(),
            "base:bed".to_string(),
            "base:no_such_block".to_string(),
        ];
        assert_eq!(
            unknown_models(sample.clone(), false, false),
            vec!["base:bed", "base:no_such_block"]
        );
        assert_eq!(
            unknown_models(sample.clone(), true, false),
            vec![
                "base:press",
                "base:kiln_ctrl",
                "base:bed",
                "base:no_such_block"
            ]
        );
        assert_eq!(unknown_models(sample, true, true).len(), 5);
    }

    #[test]
    fn default_pack_models_produce_no_false_warnings_without_factory() {
        let models = pack_models();
        let (mut registry, _, _) =
            crate::registry_setup::build_with(&Default::default(), false, false, &[]).unwrap();
        let missing = apply(&mut registry, &models).unwrap();
        let warnings = unknown_models(missing, false, false);
        assert!(warnings.is_empty(), "意外缺失的模型告警：{warnings:?}");
    }

    #[test]
    fn real_missing_base_model_still_warns() {
        let mut models = pack_models();
        let dummy = models.shapes[0].1.clone();
        models
            .shapes
            .push(("base:missing_base_model".into(), dummy));
        let (mut registry, _, _) =
            crate::registry_setup::build_with(&Default::default(), false, false, &[]).unwrap();
        let missing = apply(&mut registry, &models).unwrap();
        assert_eq!(
            unknown_models(missing, false, false),
            vec!["base:missing_base_model"]
        );
    }

    #[cfg(all(feature = "factory", feature = "vault"))]
    #[test]
    fn optional_model_lists_match_default_pack_exactly() {
        let models = pack_models();
        let (mut sandbox_reg, _, _) =
            crate::registry_setup::build_with(&Default::default(), false, false, &[]).unwrap();
        let sandbox_missing: BTreeSet<String> = apply(&mut sandbox_reg, &models)
            .unwrap()
            .into_iter()
            .collect();
        let (mut factory_reg, _, _) =
            crate::registry_setup::build_with(&Default::default(), true, false, &[]).unwrap();
        let factory_missing: BTreeSet<String> = apply(&mut factory_reg, &models)
            .unwrap()
            .into_iter()
            .collect();
        let (mut full_reg, _, _) =
            crate::registry_setup::build_with(&Default::default(), true, true, &[]).unwrap();
        let full_missing = apply(&mut full_reg, &models).unwrap();
        assert!(
            full_missing.is_empty(),
            "默认全特性缺失模型：{full_missing:?}"
        );

        let expected_factory: BTreeSet<&str> = sandbox_missing
            .difference(&factory_missing)
            .map(String::as_str)
            .collect();
        let actual_factory: BTreeSet<&str> = FACTORY_MODELS.iter().copied().collect();
        assert_eq!(actual_factory, expected_factory);

        let expected_vault: BTreeSet<&str> = factory_missing.iter().map(String::as_str).collect();
        let actual_vault: BTreeSet<&str> = VAULT_MODELS.iter().copied().collect();
        assert_eq!(actual_vault, expected_vault);
    }

    #[test]
    fn base_items_expose_devices_and_core_recipe_stations() {
        let (items, recipes) = crate::default_items().unwrap();
        let devices: BTreeSet<&str> = items
            .ids()
            .filter(|&id| items.get(id).category == Category::Device)
            .map(|id| items.get(id).key.as_str())
            .collect();
        for key in ["furnace", "workbench", "chest"] {
            assert!(devices.contains(key), "缺少设备 {key}：{devices:?}");
        }
        let stations: BTreeSet<&str> = recipes.all().iter().map(|r| r.station.as_str()).collect();
        for station in ["hand", "workbench", "furnace"] {
            assert!(
                stations.contains(station),
                "缺少配方站 {station}：{stations:?}"
            );
        }
        #[cfg(not(feature = "factory"))]
        assert_eq!(
            stations,
            ["furnace", "hand", "workbench"].into_iter().collect()
        );
        #[cfg(feature = "factory")]
        assert!(stations.len() > 3, "默认构建应保留工厂配方站：{stations:?}");
    }
}
