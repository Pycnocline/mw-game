//! 实用方块：薄板与贴墙件不遮挡邻格、编号不变，门铃可右键，资源包给了外形。
#![cfg(all(feature = "blocks", feature = "factory"))]

use mw_packs::{builtin, BlockStage};
use mw_world::{BlockRegistry, Registry};

fn registry(with_blocks: bool) -> Registry {
    let reg = builtin();
    let manifests: Vec<_> = reg
        .manifests()
        .into_iter()
        .filter(|m| with_blocks || m.id != "blocks")
        .collect();
    let plan = mw_runtime::resolve_packs(mw_runtime::ENGINE_VERSION, &manifests).unwrap();
    let mut out = Registry::new();
    reg.register_blocks_at(&plan, BlockStage::Tail, &mut out)
        .unwrap();
    out
}

#[test]
fn utility_blocks_keep_ids_and_change_only_flags() {
    let (before, after) = (registry(false), registry(true));
    // (键, 可右键, 挡路)
    for (key, usable, solid) in [
        ("lift_pad", false, true),
        ("bounce_pad", false, true),
        ("desk_bell", true, false),
    ] {
        let name = format!("base:{key}");
        let id = after.lookup(&name).unwrap();
        assert_eq!(before.lookup(&name), Some(id), "{name} 编号不能变");
        assert!(!after.is_opaque(id), "{name} 不遮挡邻格");
        assert_eq!(after.is_solid(id), solid, "{name} 是否挡路");
        assert_eq!(after.is_usable(id), usable, "{name} 可否右键");
    }
}

#[test]
fn utility_shapes_are_in_the_default_pack() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/packs/default/blocks.json"
    );
    let text = std::fs::read_to_string(path).unwrap();
    for key in ["lift_pad", "bounce_pad"] {
        let head = format!("\"base:{key}\": {{");
        let at = text.find(&head).unwrap_or_else(|| panic!("缺少 {key}"));
        let rest = &text[at + head.len()..];
        let end = rest.find("\n    \"base:").unwrap_or(rest.len());
        assert!(rest[..end].contains("\"parts\""), "{key} 没有 parts");
    }
}
