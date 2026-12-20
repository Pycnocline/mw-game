//! 地形中的温控熔炉与冷却架。所有炉共用工厂的一条负载入口，拆炉即从负载表移除。
mod ops;
mod save;
mod smelter;
mod smelter_io;
mod smelter_io_save;
use crate::cmd::{parse_cmd, MachineCmd};
use crate::{FurnaceDiag, RackDiag};
use mw_machine::{CoolingRack, Dropped, Factory, Furnace, FurnaceRecipe, FurnaceSpec};
use mw_power::{LoadReq, Port, Power, PowerClient};
use mw_structure::{Facing, Formed};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent, CHUNK_SIZE};
use smelter::SmelterBlocks;
use smelter_io::{Io, Ore, Ports};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

const SPEC: FurnaceSpec = FurnaceSpec {
    port: Port {
        node: 0,
        tier: 1,
        width: 1,
        seq: 2,
    },
    heat_power: 16,
    stations: 1,
    brick_every: 20,
};
const RECIPE: FurnaceRecipe = FurnaceRecipe {
    temp_deg: 500,
    duration_ms: 1000,
    power: 8,
};
const SLOTS: usize = 4;
const COOL_MS: u64 = 500;

struct Heater {
    furnace: Furnace,
    spec: FurnaceSpec,
    recipe: FurnaceRecipe,
    terminal: Option<BlockPos>,
    node: Option<usize>,
    io: Io,
}

#[derive(Default, Clone)]
struct Loads(Arc<RwLock<BTreeMap<BlockPos, Heater>>>);

impl PowerClient for Loads {
    fn requests(&self, now: u64) -> Vec<LoadReq> {
        let rows = self.0.read().unwrap_or_else(|e| e.into_inner());
        let mut loads = Vec::new();
        for h in rows.values() {
            if let Some(node) = h.node {
                for mut req in h.furnace.requests(now) {
                    req.port.node = node;
                    loads.push(req);
                }
            }
        }
        loads
    }

    fn next_event_ms(&self, now: u64) -> Option<u64> {
        self.0
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .filter(|h| h.node.is_some())
            .filter_map(|h| h.furnace.next_event_ms(now))
            .min()
    }

    fn deliver(&mut self, now: u64) {
        for h in self
            .0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .values_mut()
        {
            if h.node.is_some() {
                h.io.deliver(now, &mut h.furnace, h.spec.stations);
            }
        }
    }

    fn step(&mut self, now: u64, granted: &[Power]) {
        let mut start = 0;
        for h in self
            .0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .values_mut()
        {
            let n = if h.node.is_some() {
                h.furnace.requests(now).len()
            } else {
                0
            };
            h.furnace.step(now, &granted[start..start + n]);
            start += n;
        }
    }
}

/// 按真实方块位置维护的温控设备。多方块窑必须成形，并通过蓝图指定的端口取电。
pub struct ThermalSite {
    controller: Option<BlockId>,
    smelters: SmelterBlocks,
    furnace: Option<BlockId>,
    rack: Option<BlockId>,
    loads: Loads,
    racks: BTreeMap<BlockPos, CoolingRack>,
    ores: Arc<[Ore]>,
    item_ports: (Option<BlockId>, Option<BlockId>),
    spilled: Vec<Dropped>,
}

impl ThermalSite {
    /// 把负载安装到同一座工厂，普通配方炉仍由工厂的普通机器表处理。
    pub fn install(factory: &mut Factory, blocks: &dyn BlockRegistry) -> Self {
        let loads = Loads::default();
        factory.plant.add_client(Box::new(loads.clone()));
        Self {
            controller: blocks.lookup("base:kiln_ctrl"),
            smelters: SmelterBlocks::new(blocks),
            furnace: blocks.lookup("base:smelting_furnace_t1"),
            rack: blocks.lookup("base:cooling_rack"),
            loads,
            racks: BTreeMap::new(),
            ores: Arc::from(Vec::new()),
            item_ports: (
                blocks.lookup(mw_structure::smelter_blueprint::ITEM_IN_BLOCK),
                blocks.lookup(mw_structure::smelter_blueprint::ITEM_OUT_BLOCK),
            ),
            spilled: Vec::new(),
        }
    }

    fn observe(&mut self, pos: BlockPos, block: BlockId, now: u64) {
        if Some(block) == self.rack {
            self.racks.entry(pos).or_insert_with(|| {
                let mut rack = CoolingRack::new(SLOTS, COOL_MS);
                rack.step(now);
                rack
            });
        }
        let smelter = self.smelters.controller_tier(block);
        if Some(block) == self.furnace || Some(block) == self.controller || smelter.is_some() {
            self.loads
                .0
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .entry(pos)
                .or_insert_with(|| {
                    let (spec, recipe) = match smelter {
                        Some(t) => (smelter::spec(t, 1), smelter::recipe(t)),
                        None => (SPEC, RECIPE),
                    };
                    let mut furnace = Furnace::new(spec, recipe);
                    furnace.step(now, &[]);
                    Heater {
                        furnace,
                        spec,
                        recipe,
                        terminal: None,
                        node: None,
                        io: Io::default(),
                    }
                });
        }
    }

    /// 在机器端点与结构复检完成后更新炉的接线。只改变拓扑，不授予额外电力。
    /// 只知道“成没成形”的调用方用它；冶炼结构要用 [`Self::apply_formed`] 给出段数与端口。
    pub fn apply(
        &mut self,
        factory: &mut Factory,
        world: &World,
        events: &[WorldEvent],
        formed: impl Fn(BlockPos) -> bool,
    ) {
        let bare = |p| {
            formed(p).then(|| Formed {
                facing: Facing::North,
                segments: 0,
                cells: Vec::new(),
                ports: Vec::new(),
            })
        };
        self.apply_formed(factory, world, events, bare);
    }

    /// 同 [`Self::apply`]，成形结构带段数与端口位置：冶炼控制器据此得到工位数与取电点。
    pub fn apply_formed(
        &mut self,
        factory: &mut Factory,
        world: &World,
        events: &[WorldEvent],
        formed: impl Fn(BlockPos) -> Option<Formed>,
    ) {
        if events.is_empty() {
            return;
        }
        let now = factory.plant.now_ms();
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new } => {
                    if old != new {
                        if Some(old) == self.rack {
                            self.racks.remove(&pos);
                        }
                        if Some(old) == self.furnace
                            || Some(old) == self.controller
                            || self.smelters.is_controller(old)
                        {
                            let gone = self
                                .loads
                                .0
                                .write()
                                .unwrap_or_else(|e| e.into_inner())
                                .remove(&pos);
                            if let Some(mut h) = gone {
                                self.spill(pos, &mut h.io);
                            }
                        }
                    }
                    self.observe(pos, new, now);
                }
                WorldEvent::ChunkLoaded(c) => {
                    for x in 0..CHUNK_SIZE {
                        for y in 0..CHUNK_SIZE {
                            for z in 0..CHUNK_SIZE {
                                let p = c.origin().offset([x, y, z]);
                                if let Some(b) = world.block(p) {
                                    self.observe(p, b, now);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        let loads = self.loads.clone();
        let mut rows = loads.0.write().unwrap_or_else(|e| e.into_inner());
        let mut terminals = Vec::new();
        for (&p, h) in rows.iter_mut() {
            if let Some(b) = world.block(p) {
                h.terminal = if Some(b) == self.controller {
                    formed(p).map(|_| p.offset([-1, 0, 0]))
                } else if let Some(tier) = self.smelters.controller_tier(b) {
                    let smelters = &self.smelters;
                    let at = |q| smelters.port_tier(world.block(q)?);
                    let info = formed(p);
                    let term = info
                        .as_ref()
                        .and_then(|f| smelter::wiring(tier, f.segments, &f.ports, at))
                        .map(|(port, eff, stations)| h.fit(eff, stations, port));
                    if let (Some(f), Some(_)) = (&info, term) {
                        let ports = self.item_ports_of(f, world, factory);
                        h.io.ores = self.ores.clone();
                        if ports.is_none() {
                            if h.io.item_mode() {
                                self.spill(p, &mut h.io);
                            }
                        } else if !h.io.item_mode() {
                            h.io.credited = h.furnace.delivered();
                        }
                        h.io.ports = ports;
                    }
                    term
                } else {
                    (Some(b) == self.furnace).then_some(p)
                };
            }
            terminals.extend(h.terminal);
        }
        // 端子交给工厂统一接线：集合没变就不重建，保住电缆局部改线的布局；
        // 集合变了由工厂整网重建一次，节点编号随之更新。
        factory.set_extra_terminals(&terminals);
        for h in rows.values_mut() {
            h.node = h.terminal.and_then(|pos| factory.extra_terminal_node(pos));
        }
    }

    /// 无源架和有源炉使用同一工厂时钟，炉的推进在电网分配阶段完成。
    pub fn step_racks(&mut self, now: u64) {
        for rack in self.racks.values_mut() {
            rack.step(now);
        }
    }
}
