//! 设备种类：控制器方块、蓝图编号、存档标签，以及成形后是否满足运转条件。

use crate::balance::RODS_PER_ASSEMBLY;
use crate::basin::FuelBasin;
use crate::boiler::{BrickBoiler, BOILER_FUELS};
use crate::device::{Device, Ids};
use crate::dry_store::DryStore;
use crate::enriched::EnrichedReactor;
use crate::fission::FissionCore;
use crate::fusion::FusionRing;
use crate::grand_turbine::GrandTurbine;
use crate::incinerator::Incinerator;
use crate::piston::Piston;
use crate::plasma::PlasmaTurbine;
use crate::pool::PoolCore;
use crate::ports::{Ports, Role};
use crate::turbine::{SteamTurbine, ROTOR_KEYS};
use mw_power::{rated_power, SourceKind};
use mw_reactor::basin::BASIN_SLOTS;
use mw_reactor::dry_store::STORE_SLOTS;
use mw_reactor::pool::SLOTS;
use mw_structure::power_plants::{self as bp, PlantPart, PLANT_PARTS};
use mw_world::BlockRegistry;

/// 物料入口口对每种可烧物品留的容量。
const PORT_ITEM_CAP: u32 = 64;
/// 池式大堆芯的物料入口能放下一整盘的燃料棒。
const POOL_ROD_CAP: u32 = (SLOTS * RODS_PER_ASSEMBLY) as u32;
/// 乏燃料水池的物料入口能放下一整池的燃料棒。
const BASIN_ROD_CAP: u32 = (BASIN_SLOTS * RODS_PER_ASSEMBLY) as u32;

/// 干式贮存场的物料入口能放下一整场的燃料棒。
const STORE_ROD_CAP: u32 = (STORE_SLOTS * RODS_PER_ASSEMBLY) as u32;

/// 一种大型发电设备。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// 大型焚烧炉。
    Incinerator,
    /// 大型汽轮机。
    Turbine,
    /// 裂变堆芯。
    Fission,
    /// 富集燃料堆。
    Enriched,
    /// 等离子涡轮。
    Plasma,
    /// 聚变环。
    Fusion,
    /// 池式大堆芯。
    Pool,
    /// 整机汽轮机组。
    GrandTurbine,
    /// 乏燃料水池，不发电。
    Basin,
    /// 干式贮存场，靠余热发一点电。
    DryStore,
    /// 砖砌锅炉，只出蒸汽。
    BrickBoiler,
    /// 小型蒸汽机，分零、一、二档。
    Piston,
}

/// 全部种类，存档标签按此顺序编号。
pub const ALL: [Kind; 12] = [
    Kind::Incinerator,
    Kind::Turbine,
    Kind::Fission,
    Kind::Enriched,
    Kind::Plasma,
    Kind::Fusion,
    Kind::Pool,
    Kind::GrandTurbine,
    Kind::Basin,
    Kind::DryStore,
    Kind::BrickBoiler,
    Kind::Piston,
];

impl Kind {
    /// 存档标签。
    pub fn tag(self) -> u8 {
        ALL.iter().position(|k| *k == self).expect("在 ALL 里") as u8
    }

    /// 由存档标签得到种类。
    pub fn from_tag(tag: u8) -> Option<Self> {
        ALL.get(usize::from(tag)).copied()
    }

    /// 蓝图编号。
    pub fn blueprint_id(self) -> &'static str {
        match self {
            Self::Incinerator => bp::INCINERATOR_ID,
            Self::Turbine => bp::TURBINE_ID,
            Self::Fission => bp::FISSION_ID,
            Self::Enriched => bp::ENRICHED_ID,
            Self::Plasma => bp::PLASMA_ID,
            Self::Fusion => bp::FUSION_ID,
            Self::Pool => bp::POOL_ID,
            Self::GrandTurbine => bp::GRAND_TURBINE_ID,
            Self::Basin => bp::BASIN_ID,
            Self::DryStore => bp::DRY_STORE_ID,
            Self::BrickBoiler => bp::BRICK_BOILER_ID,
            Self::Piston => bp::PISTON_ID,
        }
    }

    /// 控制器方块名与它的档位。
    pub fn controllers(self) -> Vec<(String, u8)> {
        match self {
            Self::Incinerator => vec![("base:incinerator_large_controller_t3".to_owned(), 3)],
            Self::Turbine => vec![("base:turbine_controller_t3".to_owned(), 3)],
            Self::Fission => vec![("base:fission_core_controller_t3".to_owned(), 3)],
            Self::Enriched => vec![("base:enriched_reactor_controller_t4".to_owned(), 4)],
            Self::Plasma => vec![("base:plasma_turbine_controller_t5".to_owned(), 5)],
            Self::Fusion => (5..=7)
                .map(|t| (format!("base:fusion_ring_controller_t{t}"), t))
                .collect(),
            Self::Pool => vec![("base:pool_core_controller_t6".to_owned(), 6)],
            Self::GrandTurbine => vec![("base:grand_turbine_controller_t6".to_owned(), 6)],
            Self::Basin => vec![("base:fuel_basin_controller_t6".to_owned(), 6)],
            Self::DryStore => vec![("base:dry_store_controller_t6".to_owned(), 6)],
            Self::BrickBoiler => vec![("base:boiler_brick_controller_t2".to_owned(), 2)],
            Self::Piston => (0..)
                .zip(bp::PISTON_CONTROLLERS)
                .map(|(t, n)| (n.to_owned(), t))
                .collect(),
        }
    }

    /// 设备是不是向电网取电的负载（能量口登记成零容量的储能口当锚点，设备按口申请功率）。
    pub fn is_load(self) -> bool {
        self == Self::Fusion
    }

    /// 发电口在电网里是缓冲发电源还是常开的发电源。
    pub fn source_kind(self) -> SourceKind {
        match self {
            Self::Incinerator
            | Self::Turbine
            | Self::Fission
            | Self::Enriched
            | Self::Plasma
            | Self::Fusion
            | Self::Pool
            | Self::GrandTurbine
            | Self::Basin
            | Self::BrickBoiler
            | Self::Piston => SourceKind::Fuel,
            // 余热不用也会散掉，和风光一样算免费能量。
            Self::DryStore => SourceKind::Free,
        }
    }

    /// 这种设备还缺哪种部件，按部件编号报第一种；部件齐了或本来不分部件为 `None`。
    pub(crate) fn missing(self, ports: &Ports) -> Option<PlantPart> {
        let id = self.blueprint_id();
        PLANT_PARTS
            .into_iter()
            .filter(|p| p.blueprint() == id)
            .find(|&p| ports.count(Role::Part(p)) < p.slots().len())
    }

    /// 成形后是否满足运转条件：口方块真的放上了，而不是留着外壳。
    pub fn ready(self, ports: &Ports) -> bool {
        let has = |r| ports.count(r) > 0;
        let power = ports.list().any(|(r, _)| matches!(r, Role::Power(_)));
        // 池式大堆芯和锅炉只出蒸汽，水池只收水和燃料，都没有能量口。
        (power || matches!(self, Self::Pool | Self::Basin | Self::BrickBoiler))
            && match self {
                Self::Incinerator => has(Role::ItemIn) || has(Role::FluidIn),
                Self::Turbine | Self::GrandTurbine => has(Role::SteamIn) && has(Role::Condensate),
                Self::Fission => true,
                Self::Plasma => has(Role::FluidIn) && has(Role::Plasma),
                Self::Fusion => has(Role::FusionFuel) && has(Role::Plasma),
                Self::Enriched => has(Role::FluidIn) && has(Role::Coolant) && has(Role::Waste),
                Self::Pool => has(Role::SteamOut) && has(Role::FluidIn) && has(Role::ItemIn),
                Self::Basin => has(Role::FluidIn) && has(Role::ItemIn) && has(Role::ItemOut),
                Self::DryStore => has(Role::ItemIn) && has(Role::ItemOut),
                Self::BrickBoiler => has(Role::ItemIn) && has(Role::FluidIn) && has(Role::FluidOut),
                Self::Piston => has(Role::FluidIn),
            }
    }

    /// 一个口机器新接上时，给它开设备要收的物品容量。
    pub(crate) fn open_port(self, role: Role, pos: mw_world::BlockPos, ports: &Ports, ids: &Ids) {
        let (keys, cap): (&[&str], u32) = match (self, role) {
            (Self::Incinerator, Role::ItemIn) => (
                &["straw", "tar_residue", "plastic_scrap", "sludge_cake"],
                PORT_ITEM_CAP,
            ),
            (Self::Turbine, Role::Controller) => (&ROTOR_KEYS, 1),
            (Self::Pool, Role::ItemIn) => (&["fission_rod_fresh"], POOL_ROD_CAP),
            (Self::Basin, Role::ItemIn) => (&["fission_rod_spent"], BASIN_ROD_CAP),
            (Self::DryStore, Role::ItemIn) => (&["fission_rod_cooled"], STORE_ROD_CAP),
            (Self::BrickBoiler, Role::ItemIn) => (&BOILER_FUELS, PORT_ITEM_CAP),
            _ => return,
        };
        ports.at(pos, |m| {
            for key in keys {
                if let Some(item) = ids.item(key) {
                    m.input.set_capacity(item, cap);
                }
            }
        });
    }

    /// 空的新设备，`tier` 是控制器档位。
    pub fn new_device(self, tier: u8) -> Box<dyn Device> {
        match self {
            Self::Incinerator => Box::new(Incinerator::new()),
            Self::Turbine => Box::new(SteamTurbine::new()),
            Self::Fission => Box::new(FissionCore::new()),
            Self::Enriched => Box::new(EnrichedReactor::new()),
            Self::Plasma => Box::new(PlasmaTurbine::new()),
            Self::Fusion => Box::new(FusionRing::new(tier)),
            Self::Pool => Box::new(PoolCore::new()),
            Self::GrandTurbine => Box::new(GrandTurbine::new()),
            Self::Basin => Box::new(FuelBasin::new()),
            Self::DryStore => Box::new(DryStore::new()),
            Self::BrickBoiler => Box::new(BrickBoiler::new()),
            Self::Piston => Box::new(Piston::new(tier)),
        }
    }

    /// 从存档字节读回设备。
    pub fn restore(self, bytes: &[u8]) -> Option<Box<dyn Device>> {
        match self {
            Self::Incinerator => Some(Box::new(Incinerator::restore(bytes)?)),
            Self::Turbine => Some(Box::new(SteamTurbine::restore(bytes)?)),
            Self::Fission => Some(Box::new(FissionCore::restore(bytes)?)),
            Self::Enriched => Some(Box::new(EnrichedReactor::restore(bytes)?)),
            Self::Plasma => Some(Box::new(PlasmaTurbine::restore(bytes)?)),
            Self::Fusion => Some(Box::new(FusionRing::restore(bytes)?)),
            Self::Pool => Some(Box::new(PoolCore::restore(bytes)?)),
            Self::GrandTurbine => Some(Box::new(GrandTurbine::restore(bytes)?)),
            Self::Basin => Some(Box::new(FuelBasin::restore(bytes)?)),
            Self::DryStore => Some(Box::new(DryStore::restore(bytes)?)),
            Self::BrickBoiler => Some(Box::new(BrickBoiler::restore(bytes)?)),
            Self::Piston => Some(Box::new(Piston::restore(bytes)?)),
        }
    }

    /// 有发光变体的部件本名（带 `base:`）：控制器、聚变环的环体段与池式大堆芯的格架，见 [`mw_world::glow`]。
    pub(crate) fn glow_parts() -> Vec<String> {
        let mut out: Vec<String> = ALL
            .iter()
            .flat_map(|k| k.controllers().into_iter().map(|(n, _)| n))
            .collect();
        out.extend((5..=7).map(|t| format!("base:fusion_ring_segment_t{t}")));
        out.push(bp::POOL_GRID_BLOCK.to_owned());
        out
    }

    /// 方块表里认得的控制器：方块编号与档位。
    pub(crate) fn lookup(
        blocks: &dyn BlockRegistry,
    ) -> std::collections::BTreeMap<mw_world::BlockId, (Kind, u8)> {
        let mut out = std::collections::BTreeMap::new();
        for kind in ALL {
            for (name, tier) in kind.controllers() {
                if let Some(id) = blocks.lookup(&name) {
                    out.insert(id, (kind, tier));
                }
                // 控制器换成待机或运转外观后仍是同一台设备。
                if let Some(g) = mw_world::glow::glow_of(blocks, &name) {
                    out.insert(g.ready, (kind, tier));
                    out.insert(g.lit, (kind, tier));
                }
            }
        }
        out
    }
}

/// 第 `tier` 档发电口的额定输出（单位/秒）。
pub fn port_rating(tier: u8) -> u64 {
    rated_power(tier)
}
