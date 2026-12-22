//! 换形方块：名单、方块表标志与资源包 `parts` 必须互相对得上。
#![cfg(all(feature = "blocks", feature = "factory"))]

use mw_packs::{builtin, BlockStage};
use mw_world::{BlockRegistry, Registry};

fn registry() -> Registry {
    let reg = builtin();
    let plan = mw_runtime::resolve_packs(mw_runtime::ENGINE_VERSION, &reg.manifests()).unwrap();
    let mut out = Registry::new();
    reg.register_blocks_at(&plan, BlockStage::Tail, &mut out)
        .unwrap();
    out
}

/// 按设计逐个写出的不挡路方块：贴墙件、小摆件与吸顶灯。其余换形方块仍挡路。
const WALK_THROUGH: [&str; 9] = [
    "desk_bell",
    "picture_frame",
    "display_frame",
    "map_frame",
    "trophy_plaque",
    "ceiling_lamp",
    "strip_light",
    "grow_lamp",
    "uv_lamp",
];

#[test]
fn shaped_blocks_keep_ids_and_only_walk_through_pieces_stop_blocking() {
    let before = {
        // 没有本包时的占位表：用来确认编号不变、只改标志。
        let reg = builtin();
        let plan = mw_runtime::resolve_packs(
            mw_runtime::ENGINE_VERSION,
            &reg.manifests()
                .into_iter()
                .filter(|m| m.id != "blocks")
                .collect::<Vec<_>>(),
        )
        .unwrap();
        let mut out = Registry::new();
        reg.register_blocks_at(&plan, BlockStage::Tail, &mut out)
            .unwrap();
        out
    };
    let after = registry();
    assert_eq!(mw_mod_blocks::SHAPED.len(), 32);
    for sh in mw_mod_blocks::SHAPED {
        let name = format!("base:{}", sh.key);
        let id = after.lookup(&name).unwrap_or_else(|| panic!("缺少 {name}"));
        assert_eq!(before.lookup(&name), Some(id), "{name} 编号不能变");
        assert!(!after.is_opaque(id), "{name} 不再遮挡邻格");
        assert_eq!(
            after.is_solid(id),
            !WALK_THROUGH.contains(&sh.key),
            "{name} 是否挡路"
        );
    }
}

#[test]
fn every_shaped_block_has_parts_in_the_default_pack() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/packs/default/blocks.json"
    );
    let text = std::fs::read_to_string(path).unwrap();
    for sh in mw_mod_blocks::SHAPED {
        let head = format!("\"base:{}\": {{", sh.key);
        let at = text
            .find(&head)
            .unwrap_or_else(|| panic!("资源包缺少 {}", sh.key));
        // 条目内（到下一个条目名之前）必须有 parts。
        let rest = &text[at + head.len()..];
        let end = rest.find("\n    \"base:").unwrap_or(rest.len());
        assert!(rest[..end].contains("\"parts\""), "{} 没有 parts", sh.key);
    }
}

#[test]
fn small_blocks_are_walk_through() {
    let after = registry();
    let mut found = 0;
    for key in mw_mod_blocks::SMALL {
        // 树苗目前只是物品名单里的名字，方块表里还没有。
        let Some(id) = after.lookup(&format!("base:{key}")) else {
            continue;
        };
        assert!(!after.is_solid(id) && !after.is_opaque(id), "{key}");
        found += 1;
    }
    assert!(found > 0);
}
