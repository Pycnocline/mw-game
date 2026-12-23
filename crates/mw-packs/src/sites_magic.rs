//! 魔法玩法包的站点模块与方块绑定，由 `sites::pack_sites` 调用。

use crate::sites::PackSite;
use mw_runtime::sites::world_link::CollectRequests;
use mw_runtime::ModuleSet;

pub(crate) fn bind(
    modules: &mut ModuleSet,
    sites: &mut Vec<PackSite>,
    world_sites: &mut Vec<(&'static str, CollectRequests)>,
) {
    modules.add(mw_mod_magic::EssenceStoreModule);
    sites.push(PackSite {
        block: mw_mod_magic::STORE_BLOCK,
        target: mw_mod_magic::STORE_ID,
        place_args: "",
    });
    let net = mw_mod_magic::PORT_BLOCKS
        .into_iter()
        .chain(mw_mod_magic::TANK_BLOCKS)
        .chain(mw_mod_magic::PIPE_BLOCKS)
        .chain([(mw_mod_magic::BENCH_BLOCK, "bench")]);
    for (block, kind) in net {
        sites.push(PackSite {
            block,
            target: mw_mod_magic::STORE_ID,
            place_args: kind,
        });
    }
    modules.add(mw_mod_magic::InfusionTableModule);
    for (block, tier) in mw_mod_magic::TABLE_BLOCKS.into_iter().zip(["1", "2"]) {
        sites.push(PackSite {
            block,
            target: mw_mod_magic::TABLE_ID,
            place_args: tier,
        });
    }
    modules.add(mw_mod_magic::MagicGearModule);
    modules.add(mw_mod_magic::ResearchDeskModule);
    // 研究是团队共享的世界级系统，研究台方块只是入口，不绑站点。
    modules.add(mw_mod_magic::RiteAltarModule);
    sites.push(PackSite {
        block: mw_mod_magic::ALTAR_BLOCK,
        target: mw_mod_magic::ALTAR_ID,
        place_args: "",
    });
    world_sites.push((
        mw_mod_magic::ALTAR_ID,
        mw_runtime::sites::world_link::collect::<mw_mod_magic::AltarView>,
    ));
    modules.add(mw_mod_magic::BrewCauldronModule);
    sites.push(PackSite {
        block: mw_mod_magic::BREW_BLOCK,
        target: mw_mod_magic::BREW_ID,
        place_args: "",
    });
    modules.add(mw_mod_magic::DistillModule);
    sites.push(PackSite {
        block: mw_mod_magic::DISTILL_BLOCK,
        target: mw_mod_magic::DISTILL_ID,
        place_args: "",
    });
    modules.add(mw_mod_magic::SlowTransmuterModule);
    sites.push(PackSite {
        block: mw_mod_magic::TRANSMUTER_BLOCK,
        target: mw_mod_magic::TRANSMUTE_ID,
        place_args: "",
    });
    world_sites.push((
        mw_mod_magic::TRANSMUTE_ID,
        mw_runtime::sites::world_link::collect::<mw_mod_magic::TransmuteView>,
    ));
    modules.add(mw_mod_magic::ResearchSiteModule);
    sites.push(PackSite {
        block: mw_mod_magic::RESEARCH_BLOCK,
        target: mw_mod_magic::DESK_ID,
        place_args: "",
    });
    modules.add(mw_mod_magic::FurnaceModule);
    sites.push(PackSite {
        block: mw_mod_magic::FURNACE_BLOCK,
        target: mw_mod_magic::FURNACE_ID,
        place_args: "",
    });
    modules.add(mw_mod_magic::InfusionArmModule);
    sites.push(PackSite {
        block: mw_mod_magic::ARM_BLOCK,
        target: mw_mod_magic::ARM_ID,
        place_args: "",
    });
    modules.add(mw_mod_magic::FlowerGeneratorModule);
    for (block, kind) in mw_mod_magic::GENERATOR_BLOCKS {
        sites.push(PackSite {
            block,
            target: mw_mod_magic::GENERATOR_ID,
            place_args: kind,
        });
    }
    // 温差桩要看邻格。
    world_sites.push((
        mw_mod_magic::GENERATOR_ID,
        mw_runtime::sites::world_link::collect::<mw_mod_magic::GeneratorView>,
    ));
    modules.add(mw_mod_magic::LifeReactorModule);
    sites.push(PackSite {
        block: mw_mod_magic::REACTOR_BLOCK,
        target: mw_mod_magic::REACTOR_ID,
        place_args: "",
    });
    modules.add(mw_mod_magic::LifeCoreModule);
    for (block, tier) in mw_mod_magic::CORE_BLOCKS.into_iter().zip(["1", "2"]) {
        sites.push(PackSite {
            block,
            target: mw_mod_magic::CORE_ID,
            place_args: tier,
        });
    }
    world_sites.push((
        mw_mod_magic::CORE_ID,
        mw_runtime::sites::world_link::collect::<mw_mod_magic::CoreView>,
    ));
    modules.add(mw_mod_magic::ChargerModule);
    sites.push(PackSite {
        block: mw_mod_magic::CHARGER_BLOCK,
        target: mw_mod_magic::CHARGER_ID,
        place_args: "",
    });
    modules.add(mw_mod_magic::SewingModule);
    sites.push(PackSite {
        block: mw_mod_magic::SEWING_BLOCK,
        target: mw_mod_magic::SEWING_ID,
        place_args: "",
    });
    modules.add(mw_mod_magic::EnrichModule);
    sites.push(PackSite {
        block: mw_mod_magic::ENRICH_BLOCK,
        target: mw_mod_magic::ENRICH_ID,
        place_args: "",
    });
}
