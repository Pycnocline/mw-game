//! 接进工场：出入口是普通工场机器，能量口是电网里的负载端子。
//!
//! 设备结构上的做法与大型发电设备的负载口相同：零容量储能当锚点，
//! 每次电网求解前申请厂房的满载用电，批到的功率用于之后的推进。

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock, Weak};

use mw_machine::{Factory, Machine, SiteKind, SiteSpec};
use mw_plant_line::Res;
use mw_power::{ChargeMode, Grid, LoadReq, Power, PowerClient, MAX_TIER};
use mw_world::{BlockPos, World, WorldEvent};

use crate::site::PlantSite;
use crate::view::{HallIo, PortKind};
use crate::Catalog;

const OWNER: &str = "plant";
const PRIORITY: u8 = 3;
/// 出入口每种物品的容量（暂定）。
const PORT_CAP: u32 = 64;

struct Outlet {
    terminal: BlockPos,
    index: usize,
    demand: u64,
    granted: u64,
    port: Option<mw_power::Port>,
}

#[derive(Clone, Default)]
struct Loads(Arc<RwLock<BTreeMap<BlockPos, Outlet>>>);

impl Loads {
    fn lock(&self) -> std::sync::RwLockWriteGuard<'_, BTreeMap<BlockPos, Outlet>> {
        self.0.write().unwrap_or_else(|e| e.into_inner())
    }
}

impl PowerClient for Loads {
    fn refuel(&mut self, grid: &mut Grid, _now_ms: u64) {
        for o in self.lock().values_mut() {
            o.port = grid.spec().stores.get(o.index).map(|s| s.port);
        }
    }

    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        requests(&self.lock()).map(|(_, r)| r).collect()
    }

    fn next_event_ms(&self, _now_ms: u64) -> Option<u64> {
        None
    }

    fn step(&mut self, _now_ms: u64, granted: &[Power]) {
        let mut rows = self.lock();
        let asked: Vec<(BlockPos, u64)> = requests(&rows).map(|(p, r)| (p, r.demand)).collect();
        for o in rows.values_mut() {
            o.granted = 0;
        }
        for ((pos, demand), &got) in asked.into_iter().zip(granted) {
            if let Some(o) = rows.get_mut(&pos).filter(|_| got >= demand) {
                o.granted = demand;
            }
        }
    }
}

fn requests(rows: &BTreeMap<BlockPos, Outlet>) -> impl Iterator<Item = (BlockPos, LoadReq)> + '_ {
    rows.iter()
        .filter(|(_, o)| o.demand > 0)
        .filter_map(|(&p, o)| {
            let req = LoadReq {
                id: 0,
                port: o.port?,
                min_tier: 0,
                demand: o.demand,
            };
            Some((p, req))
        })
}

type Handle = Weak<RwLock<Machine>>;

struct Ports<'a>(&'a BTreeMap<BlockPos, Handle>);

impl Ports<'_> {
    fn with<T: Default>(&self, pos: BlockPos, f: impl FnOnce(&mut Machine) -> T) -> T {
        let Some(cell) = self.0.get(&pos).and_then(Weak::upgrade) else {
            return T::default();
        };
        let mut machine = cell.write().unwrap_or_else(|e| e.into_inner());
        f(&mut machine)
    }
}

impl HallIo for Ports<'_> {
    fn pull(&mut self, port: BlockPos, max: u64, room: &dyn Fn(Res) -> u64) -> Vec<(Res, u64)> {
        let room = |res| u32::try_from(room(res)).unwrap_or(u32::MAX);
        self.with(port, |m| {
            let mut left = u32::try_from(max).unwrap_or(u32::MAX);
            let mut out = Vec::new();
            for (item, have) in m.input.items() {
                let n = m
                    .input
                    .extract(item, have.min(left).min(room(Res::Item(item))));
                left -= n;
                if n > 0 {
                    out.push((Res::Item(item), u64::from(n)));
                }
            }
            for tank in &m.tanks_in {
                let mut tank = tank.write().unwrap_or_else(|e| e.into_inner());
                let Some((fluid, _)) = tank.contents() else {
                    continue;
                };
                let res = Res::Fluid(fluid);
                let piece = res.per_piece() as u32;
                let most = left.saturating_mul(piece);
                if let Some((fluid, n)) = tank.drain(room(res).min(most)) {
                    left -= n.div_ceil(piece);
                    out.push((Res::Fluid(fluid), u64::from(n)));
                }
            }
            out
        })
    }

    fn takes(&mut self, port: BlockPos, res: Res) -> bool {
        self.with(port, |m| match res {
            Res::Item(item) => m.output.capacity(item) > 0,
            Res::Fluid(_) => !m.tanks_out.is_empty(),
        })
    }

    fn push(&mut self, port: BlockPos, res: Res, n: u64) -> u64 {
        let n = u32::try_from(n).unwrap_or(u32::MAX);
        self.with(port, |m| match res {
            Res::Item(item) => u64::from(m.output.insert(item, n)),
            Res::Fluid(fluid) => {
                let mut put = 0;
                for tank in &m.tanks_out {
                    let mut tank = tank.write().unwrap_or_else(|e| e.into_inner());
                    if tank.contents().is_none_or(|(f, _)| f == fluid) {
                        let room = tank.space();
                        put += tank.fill(fluid, (n - put).min(room)).unwrap_or(0);
                    }
                }
                u64::from(put)
            }
        })
    }
}

/// 接在一座工场上的全部厂房。
pub struct PlantFactory {
    /// 厂房本体。
    pub site: PlantSite,
    loads: Loads,
    ports: BTreeMap<BlockPos, Handle>,
    checked_ms: u64,
}

impl PlantFactory {
    /// 把用电客户端装进工场。
    pub fn install(factory: &mut Factory, catalog: Catalog) -> Self {
        let loads = Loads::default();
        factory.plant.add_client(Box::new(loads.clone()));
        Self {
            site: PlantSite::new(catalog),
            loads,
            ports: BTreeMap::new(),
            checked_ms: factory.plant.now_ms(),
        }
    }

    /// 宿主每刻喂世界事件（可以为空）：按经过的游戏时间推进重检，再接好能量口与出入口。
    /// 返回被拆掉的终端连同厂内实物。
    pub fn on_events(
        &mut self,
        factory: &mut Factory,
        world: &World,
        events: &[WorldEvent],
    ) -> Vec<(BlockPos, mw_plant_line::Stock)> {
        let gone = self.site.on_events(world, events);
        let now = factory.plant.now_ms();
        let ticks = now.saturating_sub(self.checked_ms) / mw_plant_line::TICK_MS;
        self.checked_ms += ticks * mw_plant_line::TICK_MS;
        for _ in 0..ticks {
            self.site.recheck(world);
        }
        self.wire(factory);
        gone
    }

    fn wire(&mut self, factory: &mut Factory) {
        let mut want = Vec::new();
        for terminal in self.site.terminals().collect::<Vec<_>>() {
            let powers = self.site.power_ports(terminal);
            let each = self
                .site
                .demand(terminal)
                .div_ceil(powers.len().max(1) as u64);
            want.extend(powers.into_iter().map(|p| (p, terminal, each)));
        }
        let mut rows = self.loads.lock();
        let same = rows.len() == want.len()
            && want
                .iter()
                .all(|(p, t, _)| rows.get(p).is_some_and(|o| o.terminal == *t));
        if !same {
            let specs: Vec<(BlockPos, SiteSpec)> = want
                .iter()
                .map(|&(p, ..)| {
                    let spec = SiteSpec {
                        tier: MAX_TIER,
                        width: 1,
                        priority: PRIORITY,
                        kind: SiteKind::Store {
                            capacity: 0,
                            leak: 0,
                            charge: ChargeMode::FreeOnly,
                        },
                    };
                    (p, spec)
                })
                .collect();
            drop(rows);
            factory.set_site_terminals_for(OWNER, &specs);
            rows = self.loads.lock();
            rows.clear();
        }
        for (pos, terminal, demand) in want {
            let Some(index) = factory.power.site_store(pos) else {
                continue;
            };
            let row = rows.entry(pos).or_insert(Outlet {
                terminal,
                index,
                demand: 0,
                granted: 0,
                port: None,
            });
            (row.index, row.demand) = (index, demand);
        }
        drop(rows);
        self.ports = self
            .site
            .item_ports()
            .filter_map(|(pos, _)| {
                let id = factory.machines.machine_at(pos)?;
                Some((pos, factory.plant.machine_handle(id)?))
            })
            .collect();
        self.open_ports();
    }

    /// 物品口默认不收任何物品，按本厂的设备开出进料与出料的容量；流体口只走流体。
    fn open_ports(&self) {
        let catalog = self.site.catalog();
        for (pos, kind, hall) in self.site.ports_by_hall() {
            Ports(&self.ports).with(pos, |m| {
                if !m.tanks_in.is_empty() || !m.tanks_out.is_empty() {
                    return;
                }
                for d in catalog.devices.iter().filter(|d| d.hall == hall) {
                    let (side, goods) = match kind {
                        PortKind::In => (&mut m.input, &d.recipe.inputs),
                        _ => (&mut m.output, &d.recipe.outputs),
                    };
                    for &(item, _) in goods {
                        side.set_capacity(item, PORT_CAP);
                    }
                }
            });
        }
    }

    /// 工场推进之后按同样的游戏时间运转厂房。
    pub fn advance(&mut self, ms: u64) {
        let mut power = BTreeMap::<BlockPos, u64>::new();
        for o in self.loads.lock().values() {
            *power.entry(o.terminal).or_default() += o.granted;
        }
        let power = |p| power.get(&p).copied().unwrap_or(0);
        self.site.run(ms, power, &mut Ports(&self.ports));
    }
}
