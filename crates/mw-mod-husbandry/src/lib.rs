//! 一座木蜂箱、一格成年家畜栏与生物模拟舱，共用按件预留的产物仓。
//! `queen field shade` 放入母蜂和雄蜂，`adult dairy|fleece|fowl` 入栏，`feed 微份` 补饲料。
//! `pod 功率 补充培养基微份` 接入骨行者档案，`take 物品名 件数` 取货，`capacity 件数` 调容量。
//! 饲料和培养基每份均为 120 微份。库位在开工时预留，停电保留已支付的模拟周期。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod apiary;
mod coords;
mod frames;
mod herds;
pub mod host;
mod hosted;
mod individual;
mod io;
mod livestock;
mod pasture;
mod pasture_save;
mod persist;
mod site;
mod snapshot;
mod specimens;
pub use apiary::{Apiary, ApiaryReadout};
pub use frames::{Fitted, Frames};
pub use herds::{herd_species, Herds};
pub use hosted::{
    ApiarySite, ApiarySitesModule, ApiarySnapshot, APIARY_SITES_ID, INDUSTRIAL_BLOCK, WOOD_BLOCK,
};
pub use individual::{bee_from_item, bee_item, DRONE_ITEM, QUEEN_ITEM};
pub use livestock::{
    AnimalRecord, AnimalStatus, AnimalUse, Livestock, BREED_COOLDOWN_MS, BREED_RADIUS_MM,
    DIRECT_JUVENILE_MS, EGG_LAY_INTERVAL_MS, LOVE_DURATION_MS, MILK_COOLDOWN_MS, SHEAR_COOLDOWN_MS,
    SHEAR_YIELD,
};
pub use mw_husbandry::{bee_genome_bytes, bee_genome_from_hex, bee_mutations, bee_schema};
pub use site::Site;
pub use snapshot::HusbandrySnapshot;
mod system;
pub use host::{PastureHost, PenPos, Stray};
use mw_husbandry::{AnimalDef, Archive, BeeRules, Drop, Hive, Pen, Pod, PodDef, Trough};
use mw_runtime::{BuildError, Builder, Module};
pub use pasture::{
    pasture_defs, species_index, Pasture, PenEntry, BIND_RADIUS_MM, FODDER, FODDER_UNIT_MICRO,
    PASTURE_SPECIES, PEN_CELLS,
};
use std::{collections::BTreeMap, sync::Arc};
pub use system::{HusbandrySystem, Produced};

/// 系统、模块与存档域标识。
pub const HUSBANDRY_ID: &str = "base:husbandry";
/// 从世界种子与生物表初始化。
pub struct HusbandryModule;

struct Rules {
    bees: BeeRules,
    animals: Vec<AnimalDef>,
    archive: Archive,
    pod: PodDef,
}
impl Rules {
    fn new() -> Result<Self, BuildError> {
        let bees = BeeRules::from_json(mw_husbandry::BEE_DATA).map_err(BuildError::Invalid)?;
        let animals = [
            ("dairy", 300000, "base:fodder", 120, "base:milk", 1000),
            ("fleece", 600000, "base:fodder", 120, "base:fleece", 2000),
            ("fowl", 240000, "base:produce_wheat", 30, "base:egg", 1000),
        ]
        .map(|(id, cycle_ms, feed, feed_micro, out, rate)| AnimalDef {
            id: format!("base:animal_{id}"),
            cycle_ms,
            feed_item: feed.into(),
            feed_micro,
            products: vec![(out.into(), rate)],
            gestation_ms: 600000,
            juvenile_ms: 1200000,
            cull: vec![],
        })
        .to_vec();
        let archive = Archive {
            id: "base:bone_walker".into(),
            drops: [
                ("base:bone_shard", 1500, true),
                ("base:silk_thread", 600, true),
                ("base:bone_crown", 1000, false),
            ]
            .map(|(item, rate_milli, simulable)| Drop {
                item: item.into(),
                rate_milli,
                simulable,
            })
            .to_vec(),
        };
        let pod = PodDef {
            cycle_ms: 30000,
            power_w: 128,
            medium_item: "base:medium".into(),
            medium_micro: 30,
        };
        Ok(Self {
            bees,
            animals,
            archive,
            pod,
        })
    }
}

impl HusbandryModule {
    /// 构造空场地。每种物品只在收集或取出时改变库存。
    pub fn system(seed: u64) -> Result<HusbandrySystem, BuildError> {
        Ok(HusbandrySystem {
            rules: Arc::new(Rules::new()?),
            now: 0,
            house: Hive::wood(1, seed),
            pod: Pod::new(),
            pen: Pen::new(4),
            trough: Trough::default(),
            adult: None,
            next_pen: None,
            offspring: vec![],
            power: 0,
            medium: 0,
            progress: 0,
            energy: 0,
            capacity: 512,
            free: 512,
            outputs: BTreeMap::new(),
            pod_stalled: false,
            hive_stalled: false,
            pasture: Pasture::new(),
            site: Site::default(),
            apiary: Apiary::new(seed),
            frames: Frames::default(),
            herds: Herds::default(),
        })
    }
}
impl Module for HusbandryModule {
    fn id(&self) -> &'static str {
        HUSBANDRY_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let s = Self::system(b.seed())?;
        let reg = b.registry();
        for kind in ["entity", "block", "item"] {
            reg.kind(kind);
        }
        reg.ids(
            "block",
            [
                "base:apiary_wood",
                "base:trough",
                "base:pen_fence",
                "base:sim_pod_t4",
            ]
            .map(String::from),
        )?;
        reg.ids("entity", s.rules.animals.iter().map(|a| a.id.clone()))?;
        reg.ids(
            "item",
            [
                "base:creature_archive",
                "base:bee_princess",
                "base:bee_drone",
                "base:bee_queen",
            ]
            .map(String::from),
        )?;
        b.system(s)
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "husbandry",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["husbandry"],
    domains: &[HUSBANDRY_ID],
};
