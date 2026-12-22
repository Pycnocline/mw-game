//! 默认内容进世界时的贴图余量：超过门槛就让持续集成失败，而不是等玩家进不了世界。

use mw_graphics::voxel::layers::dedupe;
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

#[test]
fn only_an_explicit_modern_theme_is_modern() {
    use super::declares_modern;
    assert!(declares_modern(r#"{"ui_theme":"modern"}"#));
    assert!(!declares_modern(r#"{"ui_theme":"classic"}"#));
    assert!(!declares_modern(r#"{"id":"default"}"#));
    assert!(!declares_modern("broken"));
}
