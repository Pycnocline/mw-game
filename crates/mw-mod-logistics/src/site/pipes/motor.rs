//! 小型动力机：贴在抽取管旁的动力机在电网里登记一个零容量的负载口，抽取管每次脉冲向电网取电。
//!
//! 口的位置就是动力机方块的位置，电缆接到它旁边即可。口在电网里的节点会随电缆改动变，
//! 所以每次求解前由 [`MotorPorts`] 把最新的端口写回线上的电机端口。单机与服务端共用同一条路径：
//! 登记发生在 `run_pipes*` 里，取电发生在工厂推进里。

use super::drive::neighbours;
use super::*;
use mw_logistics::conduit::Part;
use mw_logistics::grid::MotorPort;
use mw_logistics::links::LinkSet;
use mw_logistics::tree_set::TreeSet;
use mw_machine::{SiteKind, SiteSpec};
use mw_power::{ChargeMode, Grid, LoadReq, Power as Watts, PowerClient};

/// 站点口的所有者名。
const OWNER: &str = "logistics";
/// 小型动力机能接的最高电缆档位（内容表标为二级）。
const TIER: u8 = 2;

/// 每条线的动力机口在电网里的储能口序号，与线集里的物品线一一对应。
pub(super) type MotorSlots = Shared<Vec<Option<usize>>>;

/// 每次求解前把动力机口的最新端口写回线上。只刷新端口，不申请电，不占事件。
pub(super) struct MotorPorts {
    pub links: Shared<LinkSet>,
    pub slots: MotorSlots,
    /// 分叉管网：口序号与树一一对应。
    pub trees: Shared<TreeSet>,
    pub tree_slots: MotorSlots,
}

/// 动力机的电网状态：每条线的口序号，和上次登记到电网的口。
pub(super) struct Motors {
    pub slots: MotorSlots,
    pub tree_slots: MotorSlots,
    pub(super) want: Vec<(BlockPos, SiteSpec)>,
}

impl Motors {
    /// 把端口刷新客户端挂到工厂上。
    pub(super) fn attach(
        factory: &mut Factory,
        links: &Shared<LinkSet>,
        trees: &Shared<TreeSet>,
    ) -> Self {
        let slots: MotorSlots = Arc::new(RwLock::new(Vec::new()));
        let tree_slots: MotorSlots = Arc::new(RwLock::new(Vec::new()));
        factory.plant.add_client(Box::new(MotorPorts {
            links: links.clone(),
            slots: slots.clone(),
            trees: trees.clone(),
            tree_slots: tree_slots.clone(),
        }));
        Self {
            slots,
            tree_slots,
            want: Vec::new(),
        }
    }
}

impl PowerClient for MotorPorts {
    fn refuel(&mut self, grid: &mut Grid, _now_ms: u64) {
        let slots = self.slots.read().unwrap_or_else(|e| e.into_inner());
        let mut links = self.links.write().unwrap_or_else(|e| e.into_inner());
        let stores = &grid.spec().stores;
        for (link, slot) in links.items.iter_mut().zip(slots.iter()) {
            if let (Some(m), Some(store)) = (&mut link.motor, slot.and_then(|i| stores.get(i))) {
                m.port = store.port;
            }
        }
        let slots = self.tree_slots.read().unwrap_or_else(|e| e.into_inner());
        let mut trees = self.trees.write().unwrap_or_else(|e| e.into_inner());
        for (link, slot) in trees.items.iter_mut().zip(slots.iter()) {
            if let (Some(m), Some(store)) = (link.motor_mut(), slot.and_then(|i| stores.get(i))) {
                m.port = store.port;
            }
        }
    }

    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        Vec::new()
    }

    fn next_event_ms(&self, _now_ms: u64) -> Option<u64> {
        None
    }

    fn step(&mut self, _now_ms: u64, _granted: &[Watts]) {}

    fn supports_parallel_window(&self) -> bool {
        true
    }
}

impl Pipes {
    /// 贴在抽取管旁的驱动件位置和种类，先按手摇、发条、动力机的顺序取。
    pub(super) fn drive_cell(&self, head: BlockPos) -> Option<(BlockPos, Part)> {
        neighbours(head)
            .into_iter()
            .filter_map(|n| self.parts.get(&n).map(|p| (n, *p)))
            .filter(|(_, p)| !matches!(p, Part::TransferNode | Part::RouteNode | Part::RouteDesk))
            .min_by_key(|(_, p)| *p)
    }

    /// 让电网里的动力机口与世界里的小型动力机一致。必须在重建管线前调用，
    /// 这样新线能查到口的序号。没有变化时不动电网。
    pub fn sync_drivers(&mut self, factory: &mut Factory) {
        let spec = SiteSpec {
            tier: TIER,
            width: 1,
            priority: 0,
            kind: SiteKind::Store {
                capacity: 0,
                leak: 0,
                charge: ChargeMode::FreeOnly,
            },
        };
        let want: Vec<(BlockPos, SiteSpec)> = self
            .parts
            .iter()
            .filter(|(_, p)| **p == Part::SmallDriver)
            .map(|(pos, _)| (*pos, spec))
            .collect();
        if want != self.motors.want {
            factory.set_site_terminals_for(OWNER, &want);
            self.motors.want = want;
        }
    }

    /// 这条线的动力机端口和它的口序号，没有动力机或口还没登记时返回 `None`。
    pub(super) fn motor_for(&self, run: &Run, factory: &Factory) -> Option<(MotorPort, usize)> {
        self.motor_at(*run.chain.cells.first()?, factory)
    }

    /// 以 `head` 为源端第一格的动力机端口，直链和分叉管网共用。
    pub(super) fn motor_at(&self, head: BlockPos, factory: &Factory) -> Option<(MotorPort, usize)> {
        let (pos, part) = self.drive_cell(head)?;
        if part != Part::SmallDriver {
            return None;
        }
        let index = factory.power.site_store(pos)?;
        let port = factory.plant.grid().spec().stores.get(index)?.port;
        Some((MotorPort { port, min_tier: 0 }, index))
    }

    /// 线重建后记下每条线的口序号，供 [`MotorPorts`] 刷新端口。
    pub(super) fn record_motor_slots(&self, factory: &Factory) {
        let mut slots = self.motors.slots.write().unwrap_or_else(|e| e.into_inner());
        // 口的序号会随别的口增减而变，有动力机时每次都全部重查。
        if self.motors.want.is_empty() {
            slots.clear();
            return;
        }
        *slots = self
            .runs
            .iter()
            .map(|run| self.motor_for(run, factory).map(|(_, i)| i))
            .collect();
    }
}
