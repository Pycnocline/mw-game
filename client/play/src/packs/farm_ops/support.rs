//! 测试用的单格农田：模块状态、读数和水源缓存放在一起。

use crate::packs::farm::empty_farm;
use crate::packs::farm_data::{Water, DRY};
use crate::packs::farm_save::{decode, encode, WaterCache};
use crate::packs::farm_site::{pos_of, SharedSite};
use mw_crops::PlotState;
use mw_mod_farm::{CellView, FarmSystem};
use mw_runtime::System;
use mw_world::BlockPos;

pub(super) const POS: BlockPos = BlockPos::new(-1, 8, 8);

pub(super) struct Field {
    pub farm: FarmSystem,
    pub site: SharedSite,
    pub water: Option<Water>,
}

/// 在 `planted` 毫秒种下一株小麦。
pub(super) fn field(planted: u64, water: Option<Water>) -> Field {
    let site = SharedSite::new();
    site.fix_climate(mw_genome::Climate { temp: 2, humid: 1 });
    let mut farm = empty_farm(&site);
    let arg = format!("{},{},{}", POS.x, POS.y, POS.z);
    farm.run(planted, &format!("plant {arg} base:crop_wheat"))
        .unwrap();
    Field { farm, site, water }
}

impl Field {
    pub fn cell(&self) -> CellView {
        self.farm.cell_at(pos_of(POS)).unwrap()
    }
    pub fn state(&self) -> PlotState {
        self.cell().state.unwrap()
    }
    /// 新读数从 `from` 起生效：之前沿用已缓存的水，没有缓存时一直用新值。
    pub fn grow(&mut self, from: u64, to: u64, water: Water) {
        let cur = water != DRY;
        let old = self.water.map_or(cur, |w| w != DRY);
        self.site.set(POS, old, cur, from);
        self.water = Some(water);
        self.farm.advance(to);
        self.site.settle();
    }
    pub fn bytes(&self) -> Vec<u8> {
        self.farm.save()
    }
    pub fn saved(&self) -> Vec<u8> {
        encode(
            &self.farm,
            &self.cache(),
            &Default::default(),
            &Default::default(),
        )
    }
    pub fn cache(&self) -> WaterCache {
        self.water.map(|w| (POS, w)).into_iter().collect()
    }
    /// 存档再读回，读回的地块要等下次采样才就绪。
    pub fn reload(self) -> Self {
        let (farm, cache, _, _) = decode(&self.saved(), &empty_farm(&self.site)).unwrap();
        Self {
            farm,
            site: self.site,
            water: cache.get(&POS).copied(),
        }
    }
}
