//! 旧表对照测试用的小工具。

use mw_items::{ItemId, ItemRegistry, Kind, Recipe};

pub fn recipe_signature(
    items: &ItemRegistry,
    r: &Recipe,
) -> (String, String, Vec<Option<String>>, String, u32) {
    let key = |id: ItemId| items.get(id).key.clone();
    let kind_keys = match &r.kind {
        Kind::Shapeless(xs) => xs.iter().map(|&id| Some(key(id))).collect(),
        Kind::Shaped { cells, .. } => cells.iter().map(|c| c.map(key)).collect(),
        Kind::Process { inputs, .. } => inputs
            .iter()
            .map(|s| Some(format!("{}:{}", key(s.item), s.count)))
            .collect(),
    };
    (
        r.id.clone(),
        r.station.clone(),
        kind_keys,
        key(r.output.item),
        r.output.count,
    )
}

pub fn is_high_tier_vault(id: &str) -> bool {
    id.starts_with("vault_bulk_")
        || id.starts_with("vault_") && ["_5", "_6", "_7"].iter().any(|t| id.ends_with(t))
}
