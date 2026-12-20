//! 无窗口宿主各模块的静态 `PackManifest` 映射与确定性解析辅助。

use mw_runtime::{resolve_packs, PackError, PackManifest, PackPlan, ENGINE_VERSION};

/// 按模块标识查询对应的编译期静态 `PackManifest`，来自 `mw-packs` 的注册表。
pub(super) fn manifest_for(id: &str) -> Option<PackManifest> {
    mw_packs::builtin().by_module(id)
}

/// 按给定模块标识集合去重并经 `resolve_packs` 生成确定性装配计划。
pub(super) fn resolve_ids_plan(ids: &[&str]) -> Result<PackPlan, PackError> {
    let mut manifests: Vec<PackManifest> = Vec::new();
    for &id in ids {
        if let Some(m) = manifest_for(id) {
            if !manifests.iter().any(|existing| existing.id == m.id) {
                manifests.push(m);
            }
        }
    }
    resolve_packs(ENGINE_VERSION, &manifests)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_runtime::PackRequirements;

    #[test]
    fn headless_pack_plan_matches_deterministic_order_and_empty_base() {
        let empty = resolve_ids_plan(&[]).unwrap();
        assert!(empty.is_empty());
        assert_eq!(
            PackRequirements::from_plan(ENGINE_VERSION, &empty),
            PackRequirements::empty(ENGINE_VERSION)
        );

        let a = resolve_ids_plan(&["base:farm", "base:combat"]).unwrap();
        let b = resolve_ids_plan(&["base:combat", "base:farm"]).unwrap();
        assert_eq!(a, b);
        let ids: Vec<&str> = a.ordered.iter().map(|p| p.id).collect();
        assert_eq!(ids, vec!["combat", "farm"]);

        let factory = resolve_ids_plan(&[
            "base:structure",
            "base:power",
            "base:machine",
            "base:logistics",
            "base:fluidfield",
        ])
        .unwrap();
        let f_ids: Vec<&str> = factory.ordered.iter().map(|p| p.id).collect();
        assert_eq!(
            f_ids,
            vec!["fluidfield", "logistics", "machine", "power", "structure"]
        );
    }
}
