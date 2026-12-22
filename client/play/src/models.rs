//! 资源包的三维模型接进方块表和贴图槽位。

use mw_scene::voxel::{
    models::Models, resource::Render, slots::TextureSlots, world_mesh::block_slots,
};
use mw_world::{BlockRegistry, Registry, Shape};

/// 同名方块始终应用模型。只忽略资源包明确标注、对应玩法包未启用的缺失项。
pub fn apply(
    registry: &mut Registry,
    models: &Models,
    registered_factory: bool,
    registered_vault: bool,
) -> Result<Vec<String>, String> {
    let mut unknown = Vec::new();
    // 没启用玩法包时查不到的花草直接略过。
    for (name, bounds) in &models.crosses {
        if let Some(id) = registry.lookup(name) {
            registry.set_shape(id, Shape::Cross(*bounds))?;
        }
    }
    for (name, shape) in &models.shapes {
        if let Some(id) = registry.lookup(name) {
            registry.set_shape(id, Shape::Parts(shape.clone()))?;
            // 有厚度的模型挡不满一整格，后面的面和光都要保留，否则脚下会露黑洞。
            registry.update(id, |def| def.opaque = false)?;
            continue;
        }
        match models.feature(name) {
            Some("factory") if !registered_factory => {}
            Some("vault") if !registered_vault => {}
            _ => unknown.push(name.clone()),
        }
    }
    for (name, finish) in &models.finishes {
        if let Some(id) = registry.lookup(name) {
            registry.update(id, |def| def.finish = *finish)?;
        }
    }
    // 贴图带透明的方块不能剔掉邻面，否则透过叶缝和玻璃会看到黑洞。
    for (name, render) in &models.see_through {
        if let Some(id) = registry.lookup(name) {
            registry.update(id, |def| {
                def.opaque = false;
                def.translucent |= *render == Render::Translucent;
            })?;
        }
    }
    link_fences(registry)?;
    Ok(unknown)
}

/// 方块贴图和模型贴图合在一起分配驻留槽位。
pub fn slots(registry: &Registry, models: &Models) -> Result<TextureSlots, String> {
    TextureSlots::from_blocks_and(&block_slots(registry), models.textures().map(|t| t.0))
}

/// 管线方块的连接组：同组的互相连接。电缆 0，物品管 1，流体管 2，
/// 库网线缆没染色是 3，染色的从 4 起每色一组。栅栏自成一组，见 [`link_fences`]。
pub fn conduit_group(name: &str) -> u8 {
    if name.starts_with("base:fence_") {
        return FENCE_GROUP;
    }
    #[cfg(feature = "vault")]
    if let Some((_, color)) = mw_vault::channels::line_color(name) {
        return VAULT_GROUP + color;
    }
    if name.contains("fluid_pipe") {
        2
    } else {
        u8::from(name.contains("pipe"))
    }
}

/// 栅栏的连接组，避开管线用的低位。
const FENCE_GROUP: u8 = 30;

/// 栅栏除了互相连，也连整格实心方块和栅栏门。
fn link_fences(registry: &mut Registry) -> Result<(), String> {
    for i in 0..registry.len() {
        let id = mw_world::BlockId(i as u32);
        let Some(def) = registry.def(id) else {
            continue;
        };
        let wall = def.solid && def.opaque && matches!(def.shape, Shape::Full);
        if wall || def.name.starts_with("base:fence_gate_") {
            registry.update(id, |d| d.link_groups |= 1 << FENCE_GROUP)?;
        }
    }
    Ok(())
}

#[cfg(feature = "vault")]
const VAULT_GROUP: u8 = 3;
/// 上面全部连接组的掩码。
#[cfg(feature = "factory")]
const ALL_GROUPS: u32 = 0b11_1111_1111;

/// 没染色的库网线缆接受任何颜色的臂，染色的另外接受没染色的。
#[cfg(feature = "vault")]
pub fn link_vault_lines(registry: &mut Registry) -> Result<(), String> {
    use mw_vault::channels::{line_color, LINE_COLORS};
    let any_color = ((1u32 << LINE_COLORS.len()) - 1) << (VAULT_GROUP + 1);
    for i in 0..registry.len() {
        let id = mw_world::BlockId(i as u32);
        let Some((_, color)) = registry.def(id).and_then(|d| line_color(&d.name)) else {
            continue;
        };
        let groups = if color == 0 {
            any_color
        } else {
            1 << VAULT_GROUP
        };
        registry.set_link_groups(id, groups)?;
    }
    Ok(())
}

/// 机器壳接受全部连接组的臂：线缆和管道朝相邻机器伸出连接。管线方块自己有臂，不在此列。
#[cfg(feature = "factory")]
pub fn link_machines(
    registry: &mut Registry,
    ranges: &[std::ops::Range<u32>],
) -> Result<(), String> {
    for id in ranges.iter().flat_map(|r| r.clone()) {
        let id = mw_world::BlockId(id);
        let is_machine = match registry.def(id) {
            Some(d) => match &d.shape {
                Shape::Parts(p) => p.arms().is_none(),
                _ => d.solid,
            },
            None => false,
        };
        if is_machine {
            registry.update(id, |def| def.link_groups |= ALL_GROUPS)?;
        }
    }
    Ok(())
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
    fn missing_models_follow_metadata_even_when_geometry_is_shared() {
        let templates = Templates::parse(
            r#"{"templates":{"box":{"params":[],"boxes":[
                {"from":[0,0,0],"to":[8,8,8],"faces":{"all":"stone"}}
            ]}}}"#,
        )
        .unwrap();
        let blocks = r#"{"blocks":{
            "test:a":{"feature":"factory","parts":{"template":"box"}},
            "test:b":{"feature":"vault","parts":{"template":"box"}},
            "test:c":{"feature":"unknown","parts":{"template":"box"}},
            "test:d":{"parts":{"template":"box"}}
        }}"#;
        let models = Models::from_pack(&templates, blocks, &conduit_group).unwrap();
        let missing =
            |factory, vault| apply(&mut Registry::new(), &models, factory, vault).unwrap();
        assert_eq!(missing(false, false), ["test:c", "test:d"]);
        assert_eq!(missing(true, false), ["test:a", "test:c", "test:d"]);
        assert_eq!(
            missing(true, true),
            ["test:a", "test:b", "test:c", "test:d"]
        );
    }

    #[test]
    fn see_through_tiles_keep_the_faces_behind_them() {
        let mut models = pack_models();
        models
            .add_finishes(
                r#"{"blocks":{"base:stone":{"faces":{"all":"stone"}},
                    "base:planks":{"render":"cutout","faces":{"all":"a"}},
                    "base:dirt":{"render":"translucent","faces":{"all":"b"}}}}"#,
            )
            .unwrap();
        let (mut registry, _, _) =
            crate::registry_setup::build_with(&Default::default(), false, false, &[]).unwrap();
        apply(&mut registry, &models, false, false).unwrap();
        let look = |name| {
            let def = registry.def(registry.lookup(name).unwrap()).unwrap();
            (def.opaque, def.translucent)
        };
        assert_eq!(look("base:stone"), (true, false));
        assert_eq!(look("base:planks"), (false, false));
        assert_eq!(look("base:dirt"), (false, true));
    }

    #[test]
    fn default_pack_models_produce_no_false_warnings_without_factory() {
        let models = pack_models();
        let (mut registry, _, _) =
            crate::registry_setup::build_with(&Default::default(), false, false, &[]).unwrap();
        let warnings = apply(&mut registry, &models, false, false).unwrap();
        assert!(warnings.is_empty(), "意外缺失的模型告警：{warnings:?}");
    }

    #[cfg(all(feature = "factory", feature = "vault"))]
    #[test]
    fn default_pack_model_features_match_actual_registration() {
        let models = pack_models();
        let registry = |factory, vault| {
            crate::registry_setup::build_with(&Default::default(), factory, vault, &[])
                .unwrap()
                .0
        };
        let sandbox = registry(false, false);
        let factory = registry(true, false);
        let full = registry(true, true);
        for (name, _) in &models.shapes {
            assert!(full.lookup(name).is_some(), "默认全特性缺失模型：{name}");
            let expected = if sandbox.lookup(name).is_some() {
                None
            } else if factory.lookup(name).is_some() {
                Some("factory")
            } else {
                Some("vault")
            };
            assert_eq!(models.feature(name), expected, "{name}");
        }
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

    #[cfg(feature = "factory")]
    #[test]
    fn machines_accept_conduit_arms_but_conduits_do_not_need_to() {
        let models = pack_models();
        let (registry, _, _) =
            crate::registry_setup::build_with(&models, true, false, &[]).unwrap();
        let groups = |n: &str| {
            registry
                .def(registry.lookup(n).unwrap())
                .unwrap()
                .link_groups
        };
        assert_eq!(groups("base:press"), super::ALL_GROUPS);
        assert_eq!(groups("base:generator"), super::ALL_GROUPS);
        assert_eq!(groups("base:cable"), 0);
    }

    #[cfg(feature = "vault")]
    #[test]
    fn dyed_vault_lines_show_arms_only_to_the_same_color_or_undyed() {
        let models = pack_models();
        let (registry, _, _) = crate::registry_setup::build_with(&models, true, true, &[]).unwrap();
        let def = |n: &str| registry.def(registry.lookup(n).unwrap()).unwrap();
        let shows = |a: &str, b: &str| {
            let group = |n: &str| match &def(n).shape {
                mw_world::Shape::Parts(p) => p.arms().unwrap().group,
                _ => panic!("{n} 不是连接件"),
            };
            group(a) == group(b) || def(b).link_groups & (1 << group(a)) != 0
        };
        let (plain, red) = ("base:vault_line_light", "base:vault_line_light_red");
        let (red_trunk, blue) = ("base:vault_line_trunk_red", "base:vault_line_light_blue");
        assert!(shows(plain, red) && shows(red, plain) && shows(red, red_trunk));
        assert!(!shows(red, blue) && !shows(blue, red));
    }
}
