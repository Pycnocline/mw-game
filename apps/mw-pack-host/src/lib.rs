//! 两种宿主共享的静态玩法包描述，不启动任何玩法系统。
//! 通过跨宿主测试和实际接线模块核对，纯底座读取清单无需编译选装玩法。
#![forbid(unsafe_code)]
#![deny(missing_docs)]

use mw_runtime::{PackManifest, ENGINE_VERSION};

/// 本代启用的包。记录缺失时才兼容历史字段，空串表示明确选择纯底座。
pub const ACTIVE_KEY: &str = "packs.active";

const fn manifest(
    id: &'static str,
    ns: &'static [&'static str],
    domains: &'static [&'static str],
) -> PackManifest {
    PackManifest {
        id,
        version: ENGINE_VERSION,
        engine_min: ENGINE_VERSION,
        deps: &[],
        conflicts: &[],
        namespaces: ns,
        domains,
    }
}

/// 农耕接线使用的稳定存档域。
pub const FARM_MANIFEST: PackManifest = manifest("farm", &["farm"], &["farm_plots"]);
/// 畜牧接线使用的稳定存档域。
pub const HUSBANDRY_MANIFEST: PackManifest =
    manifest("husbandry", &["husbandry"], &["husbandry_state"]);
/// 战斗接线使用的稳定存档域。
pub const COMBAT_MANIFEST: PackManifest = manifest("combat", &["combat"], &["combat_state"]);

/// 描述随桌面包提供的五组选装内容。装配顺序由解析器计算，与此处的枚举顺序无关。
pub const BUILTINS: &[PackManifest] = &[
    FARM_MANIFEST,
    HUSBANDRY_MANIFEST,
    COMBAT_MANIFEST,
    manifest("fluidfield", &["fluidfield"], &["base:fluidfield"]),
    manifest("logistics", &["logistics"], &["base:logistics"]),
    manifest("machine", &["machine"], &["base:machine"]),
    manifest("power", &["power"], &["base:power", "base:block_power"]),
    manifest("structure", &["structure"], &["base:structure"]),
    manifest("vault", &["vault"], &["base:vault"]),
];

/// 世界配置沿用工厂总开关，实际握手清单仍逐项列出接线模块与版本。
pub fn profile_packs(plan: &mw_runtime::PackPlan) -> std::collections::BTreeSet<String> {
    plan.ordered
        .iter()
        .map(|m| {
            match m.id {
                "fluidfield" | "logistics" | "machine" | "power" | "structure" => "factory",
                id => id,
            }
            .to_owned()
        })
        .collect()
}

#[test]
fn profile_groups_factory_but_requirements_keep_all_nine_manifests() {
    let plan = mw_runtime::resolve_packs(ENGINE_VERSION, BUILTINS).unwrap();
    assert_eq!(plan.ordered.len(), 9);
    assert_eq!(
        profile_packs(&plan).into_iter().collect::<Vec<_>>(),
        ["combat", "factory", "farm", "husbandry", "vault"]
    );
}
