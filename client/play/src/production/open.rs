//! 开局装配：物品表、底座、工厂、库网与玩法包，并从存档恢复。

use super::PlayState;
use crate::base_state::BaseState;
use crate::pack::PackConfig;
use crate::saving::Saving;
use mw_runtime::local::LocalWorld;
use mw_world::Registry;
use std::collections::BTreeSet;

impl PlayState {
    pub fn open(
        registry: &Registry,
        seed: i64,
        mut saving: Option<&mut Saving>,
        mut config: PackConfig,
    ) -> Result<LocalWorld<Self>, String> {
        // 存档里按编号记的数据要配原来的顺序读。
        let order = match saving.as_deref() {
            Some(s) => s.item_order()?,
            None => Vec::new(),
        };
        let (items, recipes) = crate::registry_setup::build_catalog(
            config.enable_factory,
            config.enable_vault,
            &config.packs,
            &order,
        )
        .map_err(|e| format!("物品表：{e:?}"))?;
        let base = BaseState::open(registry, items, recipes, saving.as_deref_mut())?;
        let saving = saving.as_deref();
        #[cfg_attr(not(feature = "factory"), allow(unused_mut))]
        let mut now = 0u64;
        #[cfg(feature = "factory")]
        let factory = if config.enable_factory {
            let (f_items, f_recipes) = crate::registry_setup::build_catalog(
                config.enable_factory,
                config.enable_vault,
                &config.packs,
                &order,
            )
            .map_err(|e| format!("工场物品表：{e:?}"))?;
            let (mut state, clock) = match saving {
                Some(s) => s.with_store(|store| {
                    crate::factory_state::FactoryState::open(
                        registry,
                        f_items,
                        &f_recipes,
                        seed,
                        Some(store),
                    )
                }),
                None => crate::factory_state::FactoryState::open(
                    registry, f_items, &f_recipes, seed, None,
                ),
            }?;
            state.tanks.ports = base.locks.ports().clone();
            now = clock;
            let mut state = state;
            install_pack_sites(&mut state, registry)?;
            Some(state)
        } else {
            None
        };
        #[cfg(not(feature = "factory"))]
        let _ = seed;
        #[cfg(feature = "vault")]
        let vault = if config.enable_vault {
            Some(crate::vault::open(registry, saving, &base.items))
        } else {
            None
        };
        let mut unreadable = BTreeSet::new();
        if let Some(s) = saving {
            for pack in &mut config.packs {
                if let Err(e) = s.with_store(|store| pack.load(now, store)) {
                    eprintln!("玩法包 {} 读档失败：{e}", pack.id());
                    unreadable.insert(pack.id().to_string());
                }
            }
        }
        let mut simulation = LocalWorld::new(
            Self {
                base,
                actions: Default::default(),
                #[cfg(feature = "factory")]
                factory,
                #[cfg(feature = "factory")]
                beat: Default::default(),
                settled: Default::default(),
                #[cfg(feature = "vault")]
                vault,
                packs: config.packs,
                unreadable,
                #[cfg(feature = "factory")]
                models: crate::plates::Models::open(registry),
            },
            now,
        )?;
        #[cfg(feature = "factory")]
        if !config.enable_factory {
            for id in [
                mw_mod_machine::MACHINE_ID,
                mw_mod_power::BLOCK_POWER_ID,
                mw_mod_logistics::LOGISTICS_ID,
                mw_mod_structure::STRUCTURE_ID,
                mw_mod_fluidfield::FLUIDFIELD_ID,
            ] {
                let _ = simulation.disable(id);
            }
        }
        #[cfg(feature = "vault")]
        if !config.enable_vault {
            let _ = simulation.disable(mw_mod_vault::VAULT_ID);
        }
        if let Some(s) = saving {
            if let Err(e) = s.with_store(|store| simulation.restore_clock(store)) {
                eprintln!("存档里的运行时状态无法读取，已跳过并沿用默认状态：{e}");
            }
        }
        Ok(simulation)
    }
}

#[cfg(feature = "factory")]
fn install_pack_sites(
    state: &mut crate::factory_state::FactoryState,
    registry: &mw_world::Registry,
) -> Result<(), String> {
    let packs = mw_packs::pack_sites();
    let bindings: Vec<mw_factory_host::SiteBinding> = packs
        .sites
        .iter()
        .map(|s| mw_factory_host::SiteBinding {
            block: s.block,
            target: s.target,
            place_args: s.place_args,
        })
        .collect();
    state.install_sites(&packs.modules, &bindings, registry)?;
    if let Some(sites) = &mut state.sites {
        sites.set_world_sites(packs.world_sites);
        sites.watch_crafts::<mw_packs::EssenceNetView>(mw_packs::ESSENCE_NET_ID);
        sites.watch_stock::<mw_packs::CultureView>(mw_packs::LAB_ID);
        sites.watch_specimens::<mw_packs::CultureView>(mw_packs::LAB_ID);
        sites.watch_stock::<mw_packs::GeneratorView>(mw_packs::GENERATOR_ID);
        sites.watch_generation::<mw_packs::GeneratorView>(mw_packs::GENERATOR_ID);
        sites.watch_needs::<mw_packs::GeneratorView>(mw_packs::GENERATOR_ID);
        sites.watch_fed_by_chest::<mw_packs::GeneratorView>(mw_packs::GENERATOR_ID);
        sites.watch_stock::<mw_packs::BrewView>(mw_packs::BREW_ID);
        sites.watch_stock::<mw_packs::DistillView>(mw_packs::DISTILL_ID);
        sites.watch_stock::<mw_packs::FurnaceView>(mw_packs::FURNACE_ID);
        sites.watch_power::<mw_packs::FurnaceView>(mw_packs::FURNACE_ID);
        sites.watch_supplies::<mw_packs::FurnaceView>(mw_packs::FURNACE_ID);
        sites.watch_stock::<mw_packs::TableView>(mw_packs::TABLE_ID);
        sites.watch_needs::<mw_packs::TableView>(mw_packs::TABLE_ID);
        sites.watch_handled::<mw_packs::TableView>(mw_packs::TABLE_ID);
        sites.watch_needs::<mw_packs::ChargerView>(mw_packs::CHARGER_ID);
        sites.watch_stock::<mw_packs::ReactorView>(mw_packs::REACTOR_ID);
        sites.watch_supplies::<mw_packs::ReactorView>(mw_packs::REACTOR_ID);
        sites.watch_stock::<mw_packs::CoreView>(mw_packs::CORE_ID);
        sites.watch_needs::<mw_packs::CoreView>(mw_packs::CORE_ID);
        sites.watch_stock::<mw_packs::SewingView>(mw_packs::SEWING_ID);
        sites.watch_stock::<mw_packs::EnrichView>(mw_packs::ENRICH_ID);
        sites.watch_needs::<mw_packs::EnrichView>(mw_packs::ENRICH_ID);
        sites.watch_hands::<mw_packs::ArmView>(mw_packs::ARM_ID);
        sites.watch_beside_chest::<mw_packs::ArmView>(mw_packs::ARM_ID);
        sites.watch_power::<mw_packs::ArmView>(mw_packs::ARM_ID);
        sites.watch_stock::<mw_packs::AltarView>(mw_packs::ALTAR_ID);
        #[cfg(feature = "husbandry")]
        {
            sites.watch_stock::<mw_mod_husbandry::HusbandrySnapshot>(
                mw_mod_husbandry::APIARY_SITES_ID,
            );
            sites.watch_power::<mw_mod_husbandry::HusbandrySnapshot>(
                mw_mod_husbandry::APIARY_SITES_ID,
            );
            sites.watch_specimens::<mw_mod_husbandry::HusbandrySnapshot>(
                mw_mod_husbandry::APIARY_SITES_ID,
            );
        }
        crate::expedition::watch(sites);
        sites.watch_stock::<mw_packs::PuzzleView>(mw_packs::PUZZLE_ID);
        #[cfg(feature = "farm")]
        crate::farm_watch::watch(sites, registry);
    }
    Ok(())
}
