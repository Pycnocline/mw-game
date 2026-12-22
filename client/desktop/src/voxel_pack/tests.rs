//! 默认内容进世界时的贴图余量：超过门槛就让持续集成失败，而不是等玩家进不了世界。

use mw_graphics::voxel::{layers::dedupe, pack_load};
use mw_play::VoxelGame;

/// `graphics/src/device.rs` 向显卡要的纹理数组层数上限。
const LAYER_LIMIT: usize = 2048;
/// 槽位号是 u16，0 留给缺失贴图。
const SLOT_LIMIT: usize = 65_534;
/// 用量超过上限的这个百分比就报错，留出时间做分页。
const MAX_USE_PERCENT: usize = 80;

#[test]
fn tile_layers_keep_headroom() {
    let (models, problems) = super::models();
    assert!(problems.is_empty(), "{problems:?}");
    let game =
        VoxelGame::open_profile(&models, None, 1, Default::default(), Default::default()).unwrap();
    let (set, _) = super::tiles(&game.tile_blocks(), &game.tile_names());
    let layers = dedupe(&set, usize::MAX).set.layers.len();
    let slots = set.layers.len();
    println!("纹理数组 {layers}/{LAYER_LIMIT} 层，贴图槽位 {slots}/{SLOT_LIMIT}");
    assert!(
        layers * 100 <= LAYER_LIMIT * MAX_USE_PERCENT,
        "不同贴图 {layers} 张，超过 {LAYER_LIMIT} 层上限的 {MAX_USE_PERCENT}%：先做贴图分页再加内容"
    );
    assert!(
        slots * 100 <= SLOT_LIMIT * MAX_USE_PERCENT,
        "贴图槽位 {slots} 个，超过 {SLOT_LIMIT} 的 {MAX_USE_PERCENT}%"
    );
}

/// 贴图大片透明、画出来本来就占满整格的方块（玻璃、网格窗、栅闸）。
const FULL_FRAMES: [&str; 11] = [
    "base:deco_glass",
    "base:deco_void_glass_block",
    "base:exp_sluice",
    "base:glass",
    "base:glass_pigmented",
    "base:reinforced_glass_t1",
    "base:reinforced_glass_t2",
    "base:reinforced_glass_t3",
    "base:reinforced_glass_t4",
    "base:shell_window",
    "base:vault_glass",
];

#[test]
fn see_through_blocks_have_fitted_pick_boxes() {
    let (models, problems) = super::models();
    assert!(problems.is_empty(), "{problems:?}");
    let dir = super::pack_dir().unwrap();
    let blocks = std::fs::read_to_string(dir.join("blocks.json")).unwrap();
    let root: serde_json::Value = serde_json::from_str(&blocks).unwrap();
    let stack = pack_load::PackStack::new(vec![pack_load::load_dir(&dir).unwrap()]);
    let clear = |name: &str| {
        stack.texture(name).is_some_and(|t| {
            let t = t.first_frame();
            let holes = t.px.chunks_exact(4).filter(|p| p[3] < 128).count();
            holes * 10 > t.px.len() / 4
        })
    };
    for (name, entry) in root["blocks"].as_object().unwrap() {
        if entry.get("parts").is_some() {
            continue;
        }
        if entry["model"] == "cross" {
            let found = models.crosses.iter().find(|(n, _)| n == name);
            let (_, b) = found.unwrap_or_else(|| panic!("{name} 没有点选范围"));
            assert_ne!(*b, mw_world::Aabb::FULL, "{name} 的点选范围仍是整格");
            continue;
        }
        let textures = entry["faces"].as_object().into_iter().flatten();
        let see_through = textures
            .filter_map(|(_, f)| f.as_str().or_else(|| f["texture"].as_str()))
            .any(clear);
        // 看得穿又不是整框的方块要给出形状（parts 或 cross），否则选框比外观大。
        assert!(
            !see_through || FULL_FRAMES.contains(&name.as_str()) || name.starts_with("base:leaves"),
            "{name} 外观小于整格，却按整格点选"
        );
    }
}

#[test]
fn only_an_explicit_modern_theme_is_modern() {
    use super::declares_modern;
    assert!(declares_modern(r#"{"ui_theme":"modern"}"#));
    assert!(!declares_modern(r#"{"ui_theme":"classic"}"#));
    assert!(!declares_modern(r#"{"id":"default"}"#));
    assert!(!declares_modern("broken"));
}

#[test]
fn small_blocks_have_small_models_in_the_pack() {
    let dir = super::pack_dir().unwrap();
    let blocks = std::fs::read_to_string(dir.join("blocks.json")).unwrap();
    let root: serde_json::Value = serde_json::from_str(&blocks).unwrap();
    for key in [
        "sapling_oak",
        "carpet_white",
        "button",
        "lever",
        "pressure_plate_wood",
    ] {
        let entry = &root["blocks"][format!("base:{key}")];
        assert!(
            entry["model"] == "cross" || entry["parts"].is_object(),
            "{key} 没有小模型"
        );
    }
}
