//! 根据权威 [`PackRequirements`] 或存档 [`SavedPacks`] 构造本机 [`PackConfig`]。

use super::resolve_pack_plan;
use crate::pack::PackConfig;
use mw_runtime::{PackRequirements, SavedPacks, ENGINE_VERSION};

/// 根据服务端下发的权威 [`PackRequirements`] 构造客户端 [`PackConfig`]。
///
/// 校验底座版本、摘要以及必需包是否全部在本地已编译支持；空列表构造纯底座配置。
pub fn pack_config_from_requirements(req: &PackRequirements) -> Result<PackConfig, String> {
    if req.engine_version != ENGINE_VERSION {
        return Err(format!(
            "底座版本不匹配：服务端 {}，本地 {}",
            req.engine_version, ENGINE_VERSION
        ));
    }
    if !req.verify_digest() {
        return Err("服务端必需玩法包清单摘要校验失败".into());
    }
    let cfg = select_required_packs(&req.required)?;
    let local_plan = resolve_pack_plan(&cfg)?;
    let local_req = PackRequirements::from_plan(ENGINE_VERSION, &local_plan);
    req.verify_client(&local_req)
        .map_err(|e| format!("玩法包清单校验失败：{e}"))?;
    Ok(cfg)
}

#[cfg(not(any(
    feature = "factory",
    feature = "vault",
    feature = "farm",
    feature = "husbandry",
    feature = "combat"
)))]
fn select_required_packs(required: &[mw_runtime::RequiredPack]) -> Result<PackConfig, String> {
    let mut cfg = PackConfig::sandbox_only();
    cfg.enable_waypoints = required.iter().any(|e| e.id == "waypoints");
    cfg.enable_claims = required.iter().any(|e| e.id == "claims");
    if let Some(entry) = required
        .iter()
        .find(|e| e.version != ENGINE_VERSION || !matches!(e.id.as_str(), "waypoints" | "claims"))
    {
        return Err(if entry.version != ENGINE_VERSION {
            format!(
                "玩法包版本不匹配：{} 服务端 {}，本地 {}",
                entry.id, entry.version, ENGINE_VERSION
            )
        } else {
            format!(
                "本地未包含服务端必需的玩法包：{}@{}",
                entry.id, entry.version
            )
        });
    }
    Ok(cfg)
}

#[cfg(any(
    feature = "factory",
    feature = "vault",
    feature = "farm",
    feature = "husbandry",
    feature = "combat"
))]
fn select_required_packs(required: &[mw_runtime::RequiredPack]) -> Result<PackConfig, String> {
    let mut cfg = PackConfig::sandbox_only();
    #[cfg(feature = "factory")]
    let mut factory_parts = 0u8;
    for entry in required {
        if entry.version != ENGINE_VERSION {
            return Err(format!(
                "玩法包版本不匹配：{} 服务端 {}，本地 {}",
                entry.id, entry.version, ENGINE_VERSION
            ));
        }
        match entry.id.as_str() {
            #[cfg(feature = "factory")]
            "blocks" | "endgame" | "fluidfield" | "logistics" | "machine" | "magic" | "power"
            | "structure" => {
                cfg.enable_factory = true;
                factory_parts += 1;
            }
            #[cfg(feature = "vault")]
            "vault" => cfg.enable_vault = true,
            #[cfg(feature = "farm")]
            "farm" => cfg.enable_farm = true,
            #[cfg(feature = "husbandry")]
            "husbandry" => cfg.enable_husbandry = true,
            #[cfg(feature = "combat")]
            "combat" => cfg.enable_combat = true,
            // 经济包随战斗开关挂载，本身没有独立开关。
            #[cfg(feature = "combat")]
            "economy" => {}
            "waypoints" => cfg.enable_waypoints = true,
            "claims" => cfg.enable_claims = true,
            other => {
                return Err(format!(
                    "本地未包含服务端必需的玩法包：{other}@{}",
                    entry.version
                ));
            }
        }
    }
    #[cfg(feature = "factory")]
    if cfg.enable_factory && factory_parts != 8 {
        return Err("服务端工厂玩法包清单不完整".into());
    }
    Ok(cfg)
}

/// 从已有存档的 `SavedPacks` 恢复对应开关配置（仅启用存档记录且当前编译支持的包）。
pub fn pack_config_from_saved(saved: &SavedPacks) -> PackConfig {
    #[cfg(not(any(
        feature = "factory",
        feature = "vault",
        feature = "farm",
        feature = "husbandry",
        feature = "combat"
    )))]
    {
        let _ = saved;
        PackConfig::sandbox_only()
    }
    #[cfg(any(
        feature = "factory",
        feature = "vault",
        feature = "farm",
        feature = "husbandry",
        feature = "combat"
    ))]
    {
        let mut cfg = PackConfig::sandbox_only();
        for (id, _) in saved.iter() {
            match id {
                #[cfg(feature = "factory")]
                "blocks" | "endgame" | "fluidfield" | "logistics" | "machine" | "magic"
                | "power" | "structure" => {
                    cfg.enable_factory = true;
                }
                #[cfg(feature = "vault")]
                "vault" => cfg.enable_vault = true,
                #[cfg(feature = "farm")]
                "farm" => cfg.enable_farm = true,
                #[cfg(feature = "husbandry")]
                "husbandry" => cfg.enable_husbandry = true,
                #[cfg(feature = "combat")]
                "combat" => cfg.enable_combat = true,
                "waypoints" => cfg.enable_waypoints = true,
                "claims" => cfg.enable_claims = true,
                _ => {}
            }
        }
        cfg
    }
}

/// 预览存档中可用的内置玩法包开关。旧档无记录或读取失败时回退到当前编译默认配置。
/// 正式开档使用 [`crate::VoxelGame::open_profile`] 持锁校验全部启用项与历史版本。
pub fn read_saved_pack_config(dir: &std::path::Path) -> PackConfig {
    let Ok(meta) = mw_save::read_world_meta(dir) else {
        return PackConfig::default();
    };
    let Some(raw) = meta
        .records
        .get(mw_pack_host::ACTIVE_KEY)
        .or_else(|| meta.records.get(mw_runtime::SAVED_PACKS_RECORD_KEY))
    else {
        return PackConfig::default();
    };
    match SavedPacks::decode_text(raw) {
        Ok(saved) => pack_config_from_saved(&saved),
        Err(_) => PackConfig::default(),
    }
}
