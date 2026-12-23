//! 站点宿主的装配与天气通知。
use super::FactoryHost;
use mw_factory_host::{FactoryState, SiteBinding};
use mw_world::{PrecipitationAt, Registry};

/// 装配站点型玩法模块，与单机同一份汇总；装不上只记日志。
pub(super) fn install(state: &mut FactoryState, registry: &Registry) {
    // 箱子内容每步中途刷新，控制器要等刷新之后再执行。
    state.defer_controllers();
    let packs = mw_packs::pack_sites();
    let bindings: Vec<SiteBinding> = packs
        .sites
        .iter()
        .map(|s| SiteBinding {
            block: s.block,
            target: s.target,
            place_args: s.place_args,
        })
        .collect();
    if let Err(e) = state.install_sites(&packs.modules, &bindings, registry) {
        eprintln!("mw-network: 站点宿主未装配：{e}");
    }
    if let Some(sites) = &mut state.sites {
        sites.set_world_sites(packs.world_sites);
        sites.watch_crafts::<mw_packs::EssenceNetView>(mw_packs::ESSENCE_NET_ID);
        sites.set_resolver(super::domain::site_button);
        sites.watch_stock::<mw_packs::PuzzleView>(mw_packs::PUZZLE_ID);
        {
            use mw_packs::expedition as exp;
            sites.watch_stock::<exp::DepotView>(exp::DEPOT_ID);
            sites.watch_stock::<exp::PumpView>(exp::PUMP_ID);
            sites.watch_stock::<exp::LockerView>(exp::LOCKER_ID);
        }
        sites.watch_world::<mw_packs::FarmDeviceView>(
            mw_packs::FARM_DEVICES_ID,
            &mw_packs::DEVICE_PROBES,
            registry,
        );
        sites.watch_stock::<mw_packs::ApiaryView>(mw_packs::APIARY_SITES_ID);
        sites.watch_power::<mw_packs::ApiaryView>(mw_packs::APIARY_SITES_ID);
        sites.watch_specimens::<mw_packs::ApiaryView>(mw_packs::APIARY_SITES_ID);
        sites.watch_specimens::<mw_packs::CultureView>(mw_packs::LAB_ID);
        sites.watch_stock::<mw_packs::FarmDeviceView>(mw_packs::FARM_DEVICES_ID);
        sites.watch_stock::<mw_packs::FarmManagerView>(mw_packs::FARM_MANAGER_ID);
        sites.watch_stock::<mw_packs::GreenhouseView>(mw_packs::GREENHOUSE_STATION_ID);
        sites.watch_fluid::<mw_packs::GreenhouseView>(mw_packs::GREENHOUSE_STATION_ID);
        sites.watch_stock::<mw_packs::CultureView>(mw_packs::LAB_ID);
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
        sites.watch_rain::<mw_packs::FarmDeviceView>(mw_packs::FARM_DEVICES_ID);
        sites.watch_world::<mw_packs::FarmManagerView>(
            mw_packs::FARM_MANAGER_ID,
            &[mw_packs::FRAME_BLOCK],
            registry,
        );
    }
}

impl FactoryHost {
    /// 要下发的大型设备景象，和各自归属的格子。
    pub(in crate::authority) fn spectacles(
        &self,
    ) -> Vec<(mw_world::BlockPos, mw_world::spectacle::Spectacle)> {
        self.state.spectacles(&self.mirror)
    }

    /// `at` 处控制器外面配套厂房的逐格图；那里不是控制器、或设备没有配套厂房时返回 `None`。
    pub(in crate::authority) fn structure_hall(
        &self,
        at: [i32; 3],
        blocks: &dyn mw_world::BlockRegistry,
    ) -> Option<Vec<(mw_world::BlockPos, mw_world::BlockId)>> {
        let at = mw_world::BlockPos::new(at[0], at[1], at[2]);
        self.state.structures.hall_cells(at, blocks)
    }

    /// 报告当前天气：集雨桶和光伏按所在地区算。
    pub(in crate::authority) fn report_weather(&mut self, raining: bool, at: PrecipitationAt) {
        self.state.report_weather(raining, at);
    }
}
