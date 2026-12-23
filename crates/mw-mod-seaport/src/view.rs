//! 调度台的只读状态，给窗口用。

use mw_sea_lane::{Stock, Voyage};
use mw_world::BlockPos;

use crate::site::{at, key, SeaportSite};

/// 港口没在装卸的原因，只报最先要解决的一条。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockStall {
    /// 没设航线号。
    NoRoute,
    /// 没有另一座同号的调度台，或离得太近。
    NoPartner,
    /// 这条航线已经有两座码头了。
    RouteTaken,
    /// 附近没有岸桥。
    NoCrane,
    /// 有岸桥，但都不靠水。
    NoWater,
    /// 供电不够。
    Power,
    /// 到货堆场满了，船卸不下来。
    YardFull,
}

/// 一座调度台的状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DockView {
    /// 航线号，0 是没设。
    pub route: u16,
    /// 对岸的调度台。
    pub partner: Option<BlockPos>,
    /// 能用的岸桥台数。
    pub cranes: u32,
    /// 停着的原因；正常为 `None`。
    pub stall: Option<DockStall>,
    /// 船的位置。
    pub voyage: Option<Voyage>,
    /// 等着装船的货。
    pub outbound: Stock,
    /// 到了还没取走的货。
    pub inbound: Stock,
}

impl SeaportSite {
    /// `desk` 处调度台的状态；不是调度台为 `None`。
    pub fn view(&self, desk: BlockPos) -> Option<DockView> {
        let p = key(desk);
        let d = self.desks.get(&p)?;
        let (outbound, inbound) = self.lanes.yards(p)?;
        let cranes = self.assigned().get(&p).copied().unwrap_or(0);
        let partner = self.lanes.partner(p);
        let taken = || {
            let mut same = self.desks.iter().filter(|(_, o)| o.route == d.route);
            same.any(|(o, _)| self.lanes.partner(*o).is_some())
        };
        let stall = if d.route == 0 {
            Some(DockStall::NoRoute)
        } else if partner.is_none() {
            Some(if taken() {
                DockStall::RouteTaken
            } else {
                DockStall::NoPartner
            })
        } else if cranes == 0 {
            Some(if self.dry_crane_near(p) {
                DockStall::NoWater
            } else {
                DockStall::NoCrane
            })
        } else if !d.powered {
            Some(DockStall::Power)
        } else if self.lanes.yard_full(p) {
            Some(DockStall::YardFull)
        } else {
            None
        };
        Some(DockView {
            route: d.route,
            partner: partner.map(at),
            cranes,
            stall,
            voyage: self.lanes.voyage(p),
            outbound: outbound.clone(),
            inbound: inbound.clone(),
        })
    }

    fn dry_crane_near(&self, desk: mw_sea_lane::Pos) -> bool {
        let mut dry = self.cranes.iter().filter(|(_, c)| c.water.is_none());
        dry.any(|(c, _)| self.nearest(*c) == Some(desk))
    }
}
