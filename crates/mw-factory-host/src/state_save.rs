//! 工厂运行态读写各状态域的总入口；每个域的字节格式归各自的模块。

use crate::domains::{
    load_domain, PLANT_HALLS, POWERPLANTS, SEAPORT, SMELTER_IO, STORAGE, THERMAL,
};
use crate::{residency, structure_shapes, FactoryState};
use mw_save::StateStore;

impl FactoryState {
    /// 读档后对齐时钟，把停放的库存、热力与冶炼物料装回。
    pub fn align(&mut self, now_ms: u64, store: &mut dyn StateStore) -> Result<(), String> {
        if let Err(e) = self.industry.shop.factory.plant.advance_to(now_ms) {
            eprintln!("存档里的工厂时钟推进失败，已跳过：{e}");
        }
        if let Some(pending) = self.pending.take() {
            pending.install(&mut self.industry.shop.factory);
        }
        if let Some(wells) = &self.industry.wells {
            wells.settle_to(now_ms);
        }
        if let Err(e) = self.industry.load_transit(store) {
            eprintln!("存档里的管线在途状态读不出，已跳过：{e}");
        }
        load_domain(store, THERMAL, "热力状态", |b| {
            self.thermal.load(b, now_ms)
        });
        load_domain(store, POWERPLANTS, "发电设备状态", |b| {
            for why in self.powerplants.load(b)? {
                eprintln!("存档里有一台发电设备读不出，只跳过这台：{why}");
            }
            Ok(())
        });
        load_domain(store, PLANT_HALLS, "厂房状态", |b| {
            self.plant.site.load(b)
        });
        load_domain(store, SEAPORT, "港口状态", |b| self.seaport.load(b));
        load_domain(store, STORAGE, "储能阵列状态", |b| {
            self.storage.load(b)
        });
        self.load_endgame(store);
        self.load_outage(store);
        self.load_meters(store);
        self.load_pumped(store);
        if let Some(sites) = &mut self.sites {
            if let Err(e) = sites.load(store) {
                eprintln!("存档里的站点状态读不出，已跳过：{e}");
            }
        }
        load_domain(store, SMELTER_IO, "冶炼物料状态", |b| {
            self.thermal.load_io(b)
        });
        self.resume_structures();
        self.vacuum.restore(store)
    }

    /// 保存全部工厂域，返回失败的域与原因。
    pub fn save_domains(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let mut failed = self.industry.save_state(store);
        if let Err(e) = self.vacuum.persist(store) {
            failed.push(e);
        }
        if let Err(e) = residency::save(&self.industry.shop.factory, store, &mut self.site_pages) {
            failed.push(e);
        }
        if let Err(e) = structure_shapes::save(&self.structures, store) {
            failed.push(e);
        }
        if let Err(e) = self.industry.save_transit(store) {
            failed.push(e);
        }
        if let Err(e) = store.write_state(THERMAL, &self.thermal.save(self.industry.now_ms())) {
            failed.push(format!("{THERMAL}：{e}"));
        }
        if let Err(e) = store.write_state(SMELTER_IO, &self.thermal.save_io()) {
            failed.push(format!("{SMELTER_IO}：{e}"));
        }
        let plants = self.powerplants.save(&self.industry.shop.factory);
        if let Err(e) = store.write_state(POWERPLANTS, &plants) {
            failed.push(format!("{POWERPLANTS}：{e}"));
        }
        if let Err(e) = store.write_state(PLANT_HALLS, &self.plant.site.save()) {
            failed.push(format!("{PLANT_HALLS}：{e}"));
        }
        if let Err(e) = store.write_state(SEAPORT, &self.seaport.save()) {
            failed.push(format!("{SEAPORT}：{e}"));
        }
        let array = self.storage.save(&self.industry.shop.factory);
        if let Err(e) = store.write_state(STORAGE, &array) {
            failed.push(format!("{STORAGE}：{e}"));
        }
        self.save_endgame(store, &mut failed);
        self.save_outage(store, &mut failed);
        self.save_meters(store, &mut failed);
        self.save_pumped(store, &mut failed);
        if let Some(sites) = &self.sites {
            if let Err(e) = sites.save(store) {
                failed.push(e);
            }
        }
        self.save_logistics(store, &mut failed);
        failed
    }
}
