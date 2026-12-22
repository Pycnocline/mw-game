//! 单机给农业站点登记要观察的世界信息（作物、库存、下雨、畦框）。

pub(crate) fn watch(sites: &mut mw_factory_host::SiteHost, registry: &mw_world::Registry) {
    sites.watch_world::<mw_packs::FarmDeviceView>(
        mw_packs::FARM_DEVICES_ID,
        &mw_packs::DEVICE_PROBES,
        registry,
    );
    sites.watch_stock::<mw_packs::FarmDeviceView>(mw_packs::FARM_DEVICES_ID);
    sites.watch_stock::<mw_packs::FarmManagerView>(mw_packs::FARM_MANAGER_ID);
    sites.watch_stock::<mw_packs::GreenhouseView>(mw_packs::GREENHOUSE_STATION_ID);
    sites.watch_fluid::<mw_packs::GreenhouseView>(mw_packs::GREENHOUSE_STATION_ID);
    sites.watch_rain::<mw_packs::FarmDeviceView>(mw_packs::FARM_DEVICES_ID);
    sites.watch_world::<mw_packs::FarmManagerView>(
        mw_packs::FARM_MANAGER_ID,
        &[mw_packs::FRAME_BLOCK],
        registry,
    );
}
