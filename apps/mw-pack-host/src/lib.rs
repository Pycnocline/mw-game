//! 两种宿主共享的存档记录键与世界配置分组，不启动任何玩法系统。
//! 包清单本身由 `mw-packs` 的注册表生成（各 `mw-mod-*` 自己的 `MANIFEST`），不在此重复。
#![forbid(unsafe_code)]
#![deny(missing_docs)]

/// 本代启用的包。记录缺失时才兼容历史字段，空串表示明确选择纯底座。
pub const ACTIVE_KEY: &str = "packs.active";

/// 世界配置沿用工厂总开关，实际握手清单仍逐项列出接线模块与版本。
pub fn profile_packs(plan: &mw_runtime::PackPlan) -> std::collections::BTreeSet<String> {
    plan.ordered
        .iter()
        .map(|m| {
            match m.id {
                "blocks" | "endgame" | "fluidfield" | "logistics" | "machine" | "magic"
                | "power" | "structure" => "factory",
                id => id,
            }
            .to_owned()
        })
        .collect()
}
