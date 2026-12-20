//! 权威服务端的玩法包清单解析、`SavedPacks` 兼容性校验与策略加载辅助。

use anyhow::{anyhow, Result};
use mw_runtime::{
    resolve_packs, MissingPackPolicy, PackManifest, PackPlan, PackRequirements, SavedPacks, World,
    ENGINE_VERSION, SAVED_PACKS_RECORD_KEY,
};
use mw_save::{StateStore, WorldMeta};

/// 解析开服玩法包清单并导出权威必需清单。
pub(super) fn resolve_plan(manifests: &[PackManifest]) -> Result<(PackPlan, PackRequirements)> {
    let plan = resolve_packs(ENGINE_VERSION, manifests)
        .map_err(|e| anyhow!("invalid authority pack plan: {e:?}"))?;
    let requirements = PackRequirements::from_plan(ENGINE_VERSION, &plan);
    Ok((plan, requirements))
}

/// 按显式缺失策略加载世界运行时域或校验单机存档记录；旧档无记录时安全恢复。
pub(super) fn load_world_packs(
    world: &mut World,
    store: &mut dyn StateStore,
    meta: &WorldMeta,
    plan: &PackPlan,
    policy: MissingPackPolicy,
) -> Result<(bool, Vec<String>)> {
    if store.read_state("runtime-meta")?.is_some() {
        let report = world
            .load_with_policy(store, plan, policy)
            .map_err(|e| anyhow!("authority world load {e:?}"))?;
        return Ok((true, report.dormant_packs));
    }
    if let Some(raw) = meta.records.get(SAVED_PACKS_RECORD_KEY) {
        let saved =
            SavedPacks::decode_text(raw).map_err(|e| anyhow!("invalid saved packs record: {e}"))?;
        let dormant = saved
            .verify_against(plan, policy)
            .map_err(|e| anyhow!("authority pack compatibility error: {e:?}"))?;
        return Ok((false, dormant));
    }
    Ok((false, Vec::new()))
}
