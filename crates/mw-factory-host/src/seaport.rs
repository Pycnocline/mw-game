//! 港口在工厂运行态里的接线：事件、用电、调度台的进出货格、存档与只读查询。
//!
//! 调度台是一台没有配方的普通机器，所以管道、分拣和漏斗按机器的规则进出它的货格；
//! 航线推进时从进货格取货、往出货格放货。

use mw_machine::{Dropped, Factory};
use mw_mod_seaport::{Berth, DockIo, DockView, SeaportSite, Voyage};
use mw_world::{BlockPos, BlockRegistry, World, WorldEvent};

use crate::camera_power::CameraLoads;
use crate::{FactoryState, Industry};

/// 调度台方块，不带 `base:`。
const DESK: &str = "dock_office_t4";
/// 岸桥方块，不带 `base:`。
const CRANE: &str = "quay_crane_t4";
/// 用电登记的序号从这里起，与探头、站点错开。
const SEQ_BASE: u32 = 1 << 21;

/// 一个世界里的港口连同它们的用电登记。
pub(crate) struct Seaport {
    site: SeaportSite,
    loads: CameraLoads,
}

/// 调度台的进出货格。
struct DeskSlots<'a>(&'a mut Industry);

impl DockIo for DeskSlots<'_> {
    fn pull(&mut self, desk: BlockPos, room: u64) -> Vec<(u32, u64)> {
        let mut left = u32::try_from(room).unwrap_or(u32::MAX);
        let taken = self.0.with_machine(desk, |m| {
            let mut out = Vec::new();
            for (item, have) in m.input.items() {
                let n = m.input.extract(item, have.min(left));
                left -= n;
                if n > 0 {
                    out.push((item, u64::from(n)));
                }
            }
            out
        });
        taken.unwrap_or_default()
    }

    fn push(&mut self, desk: BlockPos, item: u32, n: u64) -> u64 {
        let n = u32::try_from(n).unwrap_or(u32::MAX);
        let put = self.0.with_machine(desk, |m| m.output.insert(item, n));
        u64::from(put.unwrap_or(0))
    }
}

impl Seaport {
    pub(crate) fn new(blocks: &dyn BlockRegistry) -> Self {
        Self {
            site: SeaportSite::new(blocks, DESK, CRANE),
            loads: CameraLoads::skipping(SEQ_BASE),
        }
    }

    /// 喂世界事件，返回拆掉的调度台名下的货。
    pub(crate) fn apply(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
        let gone = self.site.apply(world, events).into_iter();
        gone.map(|(pos, stock)| Dropped {
            pos,
            items: stock
                .into_iter()
                .map(|(item, n)| (item, u32::try_from(n).unwrap_or(u32::MAX)))
                .collect(),
            fluids: Vec::new(),
        })
        .collect()
    }

    /// 推进前把用电申请对齐。
    pub(crate) fn sync_loads(&mut self, factory: &mut Factory) {
        self.loads.sync(factory, self.site.demands());
    }

    /// 电网结算之后调用：先收下供电结果，再推进装卸和航行。
    pub(crate) fn advance(&mut self, industry: &mut Industry, ms: u64) {
        for (desk, on) in self.loads.results() {
            self.site.set_power(desk, on);
        }
        self.site.advance(ms, &mut DeskSlots(industry));
    }

    /// 岸桥有没有在吊箱子；那里不是岸桥为 `None`。
    pub(crate) fn motion(&self, pos: BlockPos) -> Option<bool> {
        self.site.lifting(pos)
    }

    pub(crate) fn save(&self) -> Vec<u8> {
        self.site.save()
    }

    pub(crate) fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.site.load(bytes)
    }
}

impl FactoryState {
    /// `pos` 处港口调度台的状态；不是调度台为 `None`。
    pub fn dock_view(&self, pos: BlockPos) -> Option<DockView> {
        self.seaport.site.view(pos)
    }

    /// 设调度台的航线号，0 是不通航；不是调度台或号太大返回 `false`。
    pub fn set_dock_route(&mut self, pos: BlockPos, route: u16) -> bool {
        self.seaport.site.set_route(pos, route)
    }

    /// `desk` 这座码头的船位；没有能用的岸桥为 `None`。
    pub fn dock_berth(&self, desk: BlockPos) -> Option<Berth> {
        self.seaport.site.berth(desk)
    }

    /// 全部货船的位置，画面用。
    pub fn voyages(&self) -> impl Iterator<Item = Voyage> + '_ {
        self.seaport.site.voyages()
    }
}
