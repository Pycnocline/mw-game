//! 内置玩法包清单：唯一的登记处。新增包在此加一行，宿主不再各抄一份。
//!
//! 清单一律取各 `mw-mod-*::MANIFEST`（模块拥有自己的清单）。存档只记包标识与版本，
//! 标识与版本沿用历史取值，所以旧档读得回来；清单里的 `domains` 是模块登记标识，
//! 不是写盘的域名。顺序只能在末尾追加（决定物品与生物编号）。

#[allow(unused_imports)]
use crate::registry::{NoContent, PackEntry, PackRegistry};

/// 编译期已启用的内置玩法包，顺序固定、只在末尾追加。
#[allow(clippy::vec_init_then_push)]
pub fn builtin() -> PackRegistry {
    #[allow(unused_mut)]
    let mut entries: Vec<PackEntry> = Vec::new();
    // 工厂线与库网先于农耕、畜牧、战斗：旧版物品与方块编号依赖“机器、库网在前”的追加顺序。
    #[cfg(feature = "machine")]
    entries.push(PackEntry {
        manifest: mw_mod_machine::MANIFEST,
        content: &crate::machine::Machine,
    });
    #[cfg(feature = "logistics")]
    entries.push(PackEntry {
        manifest: mw_mod_logistics::MANIFEST,
        content: &crate::logistics::Logistics,
    });
    #[cfg(feature = "structure")]
    entries.push(PackEntry {
        manifest: mw_mod_structure::MANIFEST,
        content: &crate::structure::Structure,
    });
    #[cfg(feature = "power")]
    entries.push(PackEntry {
        manifest: mw_mod_power::MANIFEST,
        content: &NoContent,
    });
    #[cfg(feature = "fluidfield")]
    entries.push(PackEntry {
        manifest: mw_mod_fluidfield::MANIFEST,
        content: &NoContent,
    });
    #[cfg(feature = "vault")]
    entries.push(PackEntry {
        manifest: mw_mod_vault::MANIFEST,
        content: &crate::vault::Vault,
    });
    #[cfg(feature = "farm")]
    entries.push(PackEntry {
        manifest: mw_mod_farm::MANIFEST,
        content: &crate::farm::Farm,
    });
    #[cfg(feature = "husbandry")]
    entries.push(PackEntry {
        manifest: mw_mod_husbandry::MANIFEST,
        content: &crate::husbandry::Husbandry,
    });
    #[cfg(feature = "combat")]
    entries.push(PackEntry {
        manifest: mw_mod_combat::MANIFEST,
        content: &crate::combat::Combat,
    });
    #[cfg(feature = "automation")]
    entries.push(PackEntry {
        manifest: mw_mod_automation::MANIFEST,
        content: &NoContent,
    });
    #[cfg(feature = "chronicle")]
    entries.push(PackEntry {
        manifest: mw_mod_chronicle::MANIFEST,
        content: &NoContent,
    });
    #[cfg(feature = "claims")]
    entries.push(PackEntry {
        manifest: mw_mod_claims::MANIFEST,
        content: &NoContent,
    });
    #[cfg(feature = "culture")]
    entries.push(PackEntry {
        manifest: mw_mod_culture::MANIFEST,
        content: &NoContent,
    });
    #[cfg(feature = "diet")]
    entries.push(PackEntry {
        manifest: mw_mod_diet::MANIFEST,
        content: &NoContent,
    });
    #[cfg(feature = "drops")]
    entries.push(PackEntry {
        manifest: mw_mod_drops::MANIFEST,
        content: &NoContent,
    });
    #[cfg(feature = "economy")]
    entries.push(PackEntry {
        manifest: mw_mod_economy::MANIFEST,
        content: &NoContent,
    });
    #[cfg(feature = "endgame")]
    entries.push(PackEntry {
        manifest: mw_mod_endgame::MANIFEST,
        content: &crate::endgame::Endgame,
    });
    #[cfg(feature = "gates")]
    entries.push(PackEntry {
        manifest: mw_mod_gates::MANIFEST,
        content: &NoContent,
    });
    #[cfg(feature = "gear")]
    entries.push(PackEntry {
        manifest: mw_mod_gear::MANIFEST,
        content: &NoContent,
    });
    #[cfg(feature = "gridstore")]
    entries.push(PackEntry {
        manifest: mw_mod_gridstore::MANIFEST,
        content: &NoContent,
    });
    #[cfg(feature = "magic")]
    entries.push(PackEntry {
        manifest: mw_mod_magic::MANIFEST,
        content: &crate::magic::Magic,
    });
    #[cfg(feature = "reactor")]
    entries.push(PackEntry {
        manifest: mw_mod_reactor::MANIFEST,
        content: &NoContent,
    });
    #[cfg(feature = "research")]
    entries.push(PackEntry {
        manifest: mw_mod_research::MANIFEST,
        content: &NoContent,
    });
    #[cfg(feature = "settle")]
    entries.push(PackEntry {
        manifest: mw_mod_settle::MANIFEST,
        content: &NoContent,
    });
    #[cfg(feature = "survey")]
    entries.push(PackEntry {
        manifest: mw_mod_survey::MANIFEST,
        content: &NoContent,
    });
    #[cfg(feature = "thermal")]
    entries.push(PackEntry {
        manifest: mw_mod_thermal::MANIFEST,
        content: &NoContent,
    });
    #[cfg(feature = "waypoints")]
    entries.push(PackEntry {
        manifest: mw_mod_waypoints::MANIFEST,
        content: &NoContent,
    });
    #[cfg(feature = "worldext")]
    entries.push(PackEntry {
        manifest: mw_mod_worldext::MANIFEST,
        content: &crate::worldext::Worldext,
    });
    // 方块状态包排在最后：它在 Tail 阶段改占位方块并追加“开”状态，编号接在全部方块之后。
    #[cfg(feature = "blocks")]
    entries.push(PackEntry {
        manifest: mw_mod_blocks::MANIFEST,
        content: &crate::blocks::Blocks,
    });
    PackRegistry::new(entries)
}

#[cfg(test)]
mod tests;
