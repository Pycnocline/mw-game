//! 设备种类：控制器方块、蓝图编号、存档标签，以及成形后是否满足运转条件。

use crate::device::{Device, Ids};
use crate::enriched::EnrichedReactor;
use crate::fission::FissionCore;
use crate::fusion::FusionRing;
use crate::incinerator::Incinerator;
use crate::plasma::PlasmaTurbine;
use crate::ports::{Ports, Role};
use crate::turbine::{SteamTurbine, ROTOR_KEYS};
use mw_power::{rated_power, SourceKind};
use mw_structure::power_plants as bp;
use mw_world::BlockRegistry;

/// 物料入口口对每种可烧物品留的容量。
const PORT_ITEM_CAP: u32 = 64;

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
}

/// 全部种类，存档标签按此顺序编号。
pub const ALL: [Kind; 6] = [
    Kind::Incinerator,
    Kind::Turbine,
    Kind::Fission,
    Kind::Enriched,
    Kind::Plasma,
    Kind::Fusion,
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
            | Self::Fusion => SourceKind::Fuel,
        }
    }

    /// 成形后是否满足运转条件：口方块真的放上了，而不是留着外壳。
    pub fn ready(self, ports: &Ports) -> bool {
        let has = |r| ports.count(r) > 0;
        let power = ports.list().any(|(r, _)| matches!(r, Role::Power(_)));
        power
            && match self {
                Self::Incinerator => has(Role::ItemIn) || has(Role::FluidIn),
                Self::Turbine => has(Role::SteamIn) && has(Role::Condensate),
                Self::Fission => true,
                Self::Plasma => has(Role::FluidIn) && has(Role::Plasma),
                Self::Fusion => has(Role::FusionFuel) && has(Role::Plasma),
                Self::Enriched => has(Role::FluidIn) && has(Role::Coolant) && has(Role::Waste),
            }
    }

    /// 一个口机器新接上时，给它开设备要收的物品容量。
    pub(crate) fn open_port(self, role: Role, pos: mw_world::BlockPos, ports: &Ports, ids: &Ids) {
        let (keys, cap): (&[&str], u32) = match (self, role) {
            (Self::Incinerator, Role::ItemIn) => {
                (&["straw", "tar_residue", "plastic_scrap"], PORT_ITEM_CAP)
            }
            (Self::Turbine, Role::Controller) => (&ROTOR_KEYS, 1),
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
        }
    }

    /// 有发光变体的部件本名（带 `base:`）：控制器与聚变环的环体段，见 [`mw_world::glow`]。
    pub(crate) fn glow_parts() -> Vec<String> {
        let mut out: Vec<String> = ALL
            .iter()
            .flat_map(|k| k.controllers().into_iter().map(|(n, _)| n))
            .collect();
        out.extend((5..=7).map(|t| format!("base:fusion_ring_segment_t{t}")));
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
