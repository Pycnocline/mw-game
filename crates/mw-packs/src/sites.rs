//! 站点型玩法模块的汇总：命令文本式、一格一站点的模块（基因实验室、蜂场）与它们绑定的方块。
//!
//! 单机与服务端都经本函数取得同一份模块集合和方块绑定，再交给工厂宿主的 `SiteHost`；
//! 本包不依赖宿主，只给描述。按特性开关编译，特性全关时集合为空。

use mw_runtime::sites::world_link::CollectRequests;
use mw_runtime::ModuleSet;

/// 一种方块与站点模块的绑定描述。字段含义同工厂宿主的 `SiteBinding`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PackSite {
    /// 方块名。
    pub block: &'static str,
    /// 站点模块的目标名。
    pub target: &'static str,
    /// 放下时附在 `place x y z` 后面的参数。
    pub place_args: &'static str,
}

/// 站点模块集合与方块绑定。
pub struct PackSites {
    /// 全部站点模块，放在同一个运行时世界里。
    pub modules: ModuleSet,
    /// 方块绑定。
    pub sites: Vec<PackSite>,
    /// 要读写世界的站点（目标名与取请求的函数），交给宿主的世界泵。
    pub world_sites: Vec<(&'static str, CollectRequests)>,
}

/// 基因实验室终端：一座站点里有培养罐、实验台和基因库，窗口从这块方块打开。
#[cfg(feature = "culture")]
pub const LAB_TERMINAL_BLOCK: &str = "base:gene_bank_t2";

/// 工业研究看板：右键看研究进度与缺的样品。
#[cfg(feature = "research")]
pub const RESEARCH_BOARD_BLOCK: &str = "base:compute_rack";

/// 按特性开关汇总站点型模块。
pub fn pack_sites() -> PackSites {
    #[cfg_attr(
        not(any(
            feature = "culture",
            feature = "husbandry",
            feature = "farm",
            feature = "blocks",
            feature = "magic",
            feature = "research"
        )),
        allow(unused_mut)
    )]
    let mut modules = ModuleSet::new();
    #[cfg_attr(
        not(any(
            feature = "culture",
            feature = "husbandry",
            feature = "farm",
            feature = "blocks",
            feature = "magic"
        )),
        allow(unused_mut)
    )]
    let mut sites = Vec::new();
    #[cfg_attr(not(feature = "magic"), allow(unused_mut))]
    let mut world_sites: Vec<(&'static str, CollectRequests)> = Vec::new();
    #[cfg(feature = "culture")]
    {
        modules.add(mw_mod_culture::CultureModule);
        sites.push(PackSite {
            block: LAB_TERMINAL_BLOCK,
            target: mw_mod_culture::CULTURE_ID,
            place_args: "",
        });
    }
    #[cfg(feature = "farm")]
    {
        modules.add(mw_mod_farm::FarmManagerModule);
        sites.push(PackSite {
            block: mw_mod_farm::MANAGER_BLOCK,
            target: mw_mod_farm::FARM_MANAGER_ID,
            place_args: "",
        });
        modules.add(mw_mod_farm::GreenhouseStationModule);
        for (block, tier) in mw_mod_farm::GREENHOUSE_BLOCKS {
            sites.push(PackSite {
                block,
                target: mw_mod_farm::GREENHOUSE_STATION_ID,
                place_args: tier,
            });
        }
        modules.add(mw_mod_farm::FarmDevicesModule);
        for (block, kind) in mw_mod_farm::DEVICE_BLOCKS {
            sites.push(PackSite {
                block,
                target: mw_mod_farm::FARM_DEVICES_ID,
                place_args: kind,
            });
        }
    }
    #[cfg(feature = "blocks")]
    {
        modules.add(mw_mod_camera::CameraModule);
        sites.push(PackSite {
            block: mw_mod_camera::CAMERA_BLOCK,
            target: mw_mod_camera::CAMERA_ID,
            place_args: "",
        });
        modules.add(mw_mod_camera::ScreenModule);
        sites.push(PackSite {
            block: mw_mod_camera::SCREEN_BLOCK,
            target: mw_mod_camera::SCREEN_ID,
            place_args: "",
        });
    }
    #[cfg(feature = "blocks")]
    {
        for (module, block) in crate::expedition::modules(&mut modules) {
            sites.push(PackSite {
                block,
                target: module,
                place_args: "",
            });
        }
        // 点灯、开闸要读写世界。
        world_sites.extend(crate::expedition::world_sites());
    }
    #[cfg(feature = "blocks")]
    {
        modules.add(mw_mod_blocks::puzzles::site::PuzzleModule);
        for (block, kind) in mw_mod_blocks::puzzles::site::PUZZLE_BLOCKS {
            sites.push(PackSite {
                block,
                target: mw_mod_blocks::puzzles::site::PUZZLE_ID,
                place_args: kind,
            });
        }
    }
    // 工业研究是团队共享的系统；算力机柜是它的看板，研究台是收样品的机器。
    #[cfg(feature = "research")]
    {
        modules.add(mw_mod_research::ResearchModule);
        sites.push(PackSite {
            block: crate::RESEARCH_BOARD_BLOCK,
            target: mw_mod_research::RESEARCH_ID,
            place_args: "",
        });
    }
    #[cfg(feature = "husbandry")]
    {
        modules.add(mw_mod_husbandry::ApiarySitesModule);
        sites.push(PackSite {
            block: mw_mod_husbandry::WOOD_BLOCK,
            target: mw_mod_husbandry::APIARY_SITES_ID,
            place_args: "wood",
        });
        sites.push(PackSite {
            block: mw_mod_husbandry::INDUSTRIAL_BLOCK,
            target: mw_mod_husbandry::APIARY_SITES_ID,
            place_args: "industrial",
        });
    }
    #[cfg(feature = "magic")]
    {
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
    }
    #[cfg(feature = "magic")]
    {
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
    }
    #[cfg(feature = "magic")]
    {
        modules.add(mw_mod_magic::BrewCauldronModule);
        sites.push(PackSite {
            block: mw_mod_magic::BREW_BLOCK,
            target: mw_mod_magic::BREW_ID,
            place_args: "",
        });
    }
    #[cfg(feature = "magic")]
    {
        modules.add(mw_mod_magic::DistillModule);
        sites.push(PackSite {
            block: mw_mod_magic::DISTILL_BLOCK,
            target: mw_mod_magic::DISTILL_ID,
            place_args: "",
        });
    }
    #[cfg(feature = "magic")]
    {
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
    }
    #[cfg(feature = "magic")]
    {
        modules.add(mw_mod_magic::ResearchSiteModule);
        sites.push(PackSite {
            block: mw_mod_magic::RESEARCH_BLOCK,
            target: mw_mod_magic::DESK_ID,
            place_args: "",
        });
    }
    #[cfg(feature = "magic")]
    {
        modules.add(mw_mod_magic::FurnaceModule);
        sites.push(PackSite {
            block: mw_mod_magic::FURNACE_BLOCK,
            target: mw_mod_magic::FURNACE_ID,
            place_args: "",
        });
    }
    #[cfg(feature = "magic")]
    {
        modules.add(mw_mod_magic::InfusionArmModule);
        sites.push(PackSite {
            block: mw_mod_magic::ARM_BLOCK,
            target: mw_mod_magic::ARM_ID,
            place_args: "",
        });
    }
    #[cfg(feature = "magic")]
    {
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
    }
    #[cfg(feature = "magic")]
    {
        modules.add(mw_mod_magic::ChargerModule);
        sites.push(PackSite {
            block: mw_mod_magic::CHARGER_BLOCK,
            target: mw_mod_magic::CHARGER_ID,
            place_args: "",
        });
    }
    PackSites {
        modules,
        sites,
        world_sites,
    }
}
