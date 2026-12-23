//! 没登记外形的方块按名字给遮挡盒，以及权威端点选判定。

use mw_world::state::Aabb;
use mw_world::{BlockId, BlockRegistry, Registry, AIR};

/// 权威端该格能否被准星点选，规则对齐客户端 `TerrainSnap`：
/// 非空气，且实心或（可见且非普通流体，或为含水植物）；未在参考表登记的非空气方块视为可点选。
pub(super) fn is_selectable(reference: &Registry, index: usize, known: Option<BlockId>) -> bool {
    if index == AIR.0 as usize {
        return false;
    }
    match known.and_then(|id| reference.def(id).map(|d| (id, d))) {
        Some((id, d)) => {
            d.solid || (d.visible && (!d.liquid || reference.submerged_in(id).is_some()))
        }
        None => true,
    }
}

/// 权威端没有登记外形的方块（工业、库网）按名字给遮挡盒。线缆和管道只算核心（资源包最细的
/// 核心是 10..22，再收 1/32 余量），连接臂不挡；太阳能板是薄板；其余按整格。
pub(super) fn unregistered_sight(name: &str) -> Aabb {
    let short = name.strip_prefix("base:").unwrap_or(name);
    // 去掉末尾的等级后缀再整名比对：`cable_junction` 这类整格方块不能算进来。
    let family = match short.rsplit_once("_t") {
        Some((head, tier)) if tier.parse::<u8>().is_ok() => head,
        _ => short,
    };
    let conduit = [
        "wire",
        "cable",
        "control_cable",
        "pipe",
        "fluid_pipe",
        "pipe_sealed",
        "pipe_wide",
        "pipe_wide_sealed",
        "pipe_extractor",
        "pipe_filter",
        "pipe_fork",
        "pipe_limiter",
        "pipe_sorter",
        "vault_line_light",
        "vault_line_trunk",
    ]
    .contains(&family)
        || ["vault_line_light_", "vault_line_trunk_"]
            .iter()
            .any(|p| short.starts_with(p));
    if conduit {
        Aabb::new([11; 3], [21; 3])
    } else if short == "solar_panel_t1" {
        Aabb::new([0; 3], [32, 5, 32])
    } else {
        Aabb::FULL
    }
}
