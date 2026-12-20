//! 玩法包静态清单汇总、确定性解析及与联机权威必需清单的互转辅助。

mod mount;
mod select;
pub use select::{pack_config_from_requirements, pack_config_from_saved, read_saved_pack_config};

use crate::pack::PackConfig;
pub(crate) use mount::prepare_pack_config;
use mw_runtime::{
    resolve_packs, PackError, PackManifest, PackPlan, PackRequirements, SavedPacks, ENGINE_VERSION,
};

#[cfg(feature = "combat")]
pub use mw_pack_host::COMBAT_MANIFEST;
#[cfg(feature = "farm")]
pub use mw_pack_host::FARM_MANIFEST;
#[cfg(feature = "husbandry")]
pub use mw_pack_host::HUSBANDRY_MANIFEST;

/// 按当前玩法包配置收集对应的静态清单列表（纯底座配置返回空切片）。
pub fn pack_manifests_for(config: &PackConfig) -> Result<Vec<PackManifest>, String> {
    if config.enable_vault && !config.enable_factory {
        return Err("库网玩法包依赖工厂玩法包，请同时启用工厂".into());
    }
    let mut manifests: Vec<PackManifest> = Vec::new();
    #[cfg(feature = "factory")]
    if config.enable_factory {
        manifests.extend([
            mw_mod_fluidfield::MANIFEST,
            mw_mod_logistics::MANIFEST,
            mw_mod_machine::MANIFEST,
            mw_mod_power::MANIFEST,
            mw_mod_structure::MANIFEST,
        ]);
    }
    #[cfg(feature = "vault")]
    if config.enable_vault {
        manifests.push(mw_mod_vault::MANIFEST);
    }
    #[cfg(feature = "farm")]
    if config.enable_farm {
        manifests.push(FARM_MANIFEST);
    }
    #[cfg(feature = "husbandry")]
    if config.enable_husbandry {
        manifests.push(HUSBANDRY_MANIFEST);
    }
    #[cfg(feature = "combat")]
    if config.enable_combat {
        manifests.push(COMBAT_MANIFEST);
    }
    mount::check_mount_ids(config)?;
    for pack in &config.packs {
        if let Some(m) = pack.manifest() {
            if manifests.iter().any(|existing| existing.id == m.id) {
                return Err(format_pack_error(&PackError::DuplicatePack(m.id.into())));
            }
            manifests.push(m);
        }
    }
    Ok(manifests)
}

/// 格式化玩法包解析错误为面向玩家与日志的清晰中文说明。
pub fn format_pack_error(err: &PackError) -> String {
    match err {
        PackError::InvalidId(pack, id) => format!("玩法包 {pack} 含非法标识：{id}"),
        PackError::DuplicatePack(pack) => format!("玩法包重复声明：{pack}"),
        PackError::NamespaceConflict(ns, a, b) => format!("命名空间 {ns} 冲突：{a} 与 {b}"),
        PackError::DomainConflict(dom, a, b) => format!("存档域 {dom} 冲突：{a} 与 {b}"),
        PackError::IncompatibleEngine(pack, need, actual) => {
            format!("玩法包 {pack} 要求底座版本 {need}，当前为 {actual}")
        }
        PackError::MissingDependency(pack, dep) => format!("玩法包 {pack} 缺少依赖：{dep}"),
        PackError::IncompatibleDependency(pack, dep, need, actual) => {
            format!("玩法包 {pack} 要求依赖 {dep} >= {need}，当前为 {actual}")
        }
        PackError::MutuallyExclusive(a, b) => format!("玩法包互斥，不能同时启用：{a} 与 {b}"),
        PackError::Cycle(ids) => format!("玩法包存在循环依赖：{}", ids.join(", ")),
        PackError::SavedPackTooNew(id, saved, cur) => {
            format!("存档中的玩法包 {id} 版本 {saved} 高于当前版本 {cur}，拒绝降级读档")
        }
        PackError::MissingRequiredPack(id, saved) => {
            format!("缺少存档必需的玩法包：{id}@{saved}")
        }
    }
}

/// 使用底座 [`resolve_packs`] 对玩法包配置执行确定性解析与冲突校验。
pub fn resolve_pack_plan(config: &PackConfig) -> Result<PackPlan, String> {
    let manifests = pack_manifests_for(config)?;
    resolve_packs(ENGINE_VERSION, &manifests).map_err(|e| format_pack_error(&e))
}

impl crate::game::VoxelGame {
    /// 当前会话已解析的确定性玩法包装配计划。
    pub fn pack_plan(&self) -> &PackPlan {
        &self.pack_plan
    }

    /// 当前会话持久化使用的玩法包版本记录（含休眠包）。
    pub fn saved_packs(&self) -> &SavedPacks {
        &self.saved_packs
    }

    /// 从当前生效装配计划导出的权威必需玩法包清单。
    pub fn pack_requirements(&self) -> &PackRequirements {
        &self.pack_requirements
    }
}
