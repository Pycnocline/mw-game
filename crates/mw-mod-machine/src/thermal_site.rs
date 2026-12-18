//! 地形中的温控熔炉与冷却架。所有炉共用工厂的一条负载入口，拆炉即从负载表移除。
mod save;
use crate::cmd::{parse_cmd, MachineCmd};
use crate::{FurnaceDiag, RackDiag};
use mw_machine::{CoolingRack, Factory, Furnace, FurnaceRecipe, FurnaceSpec};
use mw_power::{LoadReq, Port, Power, PowerClient};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent, CHUNK_SIZE};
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
    terminal: Option<BlockPos>,
    node: Option<usize>,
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
    furnace: Option<BlockId>,
    rack: Option<BlockId>,
    loads: Loads,
    racks: BTreeMap<BlockPos, CoolingRack>,
}

impl ThermalSite {
    /// 把负载安装到同一座工厂，普通配方炉仍由工厂的普通机器表处理。
    pub fn install(factory: &mut Factory, blocks: &dyn BlockRegistry) -> Self {
        let loads = Loads::default();
        factory.plant.add_client(Box::new(loads.clone()));
        Self {
            controller: blocks.lookup("base:kiln_ctrl"),
            furnace: blocks.lookup("base:smelting_furnace_t1"),
            rack: blocks.lookup("base:cooling_rack"),
            loads,
            racks: BTreeMap::new(),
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
        if Some(block) == self.furnace || Some(block) == self.controller {
            self.loads
                .0
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .entry(pos)
                .or_insert_with(|| {
                    let mut furnace = Furnace::new(SPEC, RECIPE);
                    furnace.step(now, &[]);
                    Heater {
                        furnace,
                        terminal: None,
                        node: None,
                    }
                });
        }
    }

    /// 在机器端点与结构复检完成后更新炉的接线。只改变拓扑，不授予额外电力。
    pub fn apply(
        &mut self,
        factory: &mut Factory,
        world: &World,
        events: &[WorldEvent],
        formed: impl Fn(BlockPos) -> bool,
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
                        if Some(old) == self.furnace || Some(old) == self.controller {
                            self.loads
                                .0
                                .write()
                                .unwrap_or_else(|e| e.into_inner())
                                .remove(&pos);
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
        let mut rows = self.loads.0.write().unwrap_or_else(|e| e.into_inner());
        if rows.is_empty() {
            return;
        }
        let mut terminals = factory.machines.positions();
        terminals.extend(factory.power.positions());
        for (&p, h) in rows.iter_mut() {
            if let Some(b) = world.block(p) {
                h.terminal = if Some(b) == self.controller {
                    formed(p).then(|| p.offset([-1, 0, 0]))
                } else {
                    (Some(b) == self.furnace).then_some(p)
                };
            }
            terminals.extend(h.terminal);
        }
        let net = factory.cables.network(&terminals);
        for h in rows.values_mut() {
            h.node = h.terminal.map(|pos| net.attach[&pos]);
        }
        factory.machines.rewire(&mut factory.plant, &net);
        factory.power.rewire(factory.plant.grid_mut(), &net);
    }

    /// 无源架和有源炉使用同一工厂时钟，炉的推进在电网分配阶段完成。
    pub fn step_racks(&mut self, now: u64) {
        for rack in self.racks.values_mut() {
            rack.step(now);
        }
    }

    /// 接受与加工系统一致的炉衬、批次和架上装卸命令。放置与拆除以地形为准。
    pub fn command(&mut self, now: u64, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let mut rows = self.loads.0.write().unwrap_or_else(|e| e.into_inner());
        match parse_cmd(bytes)? {
            MachineCmd::FurnaceBricks { pos, count } => {
                let f = &mut rows.get_mut(&pos).ok_or("没有熔炉")?.furnace;
                f.bricks().checked_add(count).ok_or("炉砖溢出")?;
                f.add_bricks(count);
                Ok(f.bricks().to_le_bytes().to_vec())
            }
            MachineCmd::FurnaceOrder {
                pos,
                batches,
                target_deg,
            } => {
                let h = rows.get_mut(&pos).ok_or("没有熔炉")?;
                if h.node.is_none() {
                    return Err("炉体未成形".into());
                }
                h.furnace.order(batches, target_deg)?;
                Ok(batches.to_le_bytes().to_vec())
            }
            MachineCmd::RackPut { pos, count } => {
                let rack = self.racks.get_mut(&pos).ok_or("没有冷却架")?;
                let n = count.min(u32::MAX - rack.cooled() - rack.cooling() as u32);
                Ok(rack.put(now, n).to_le_bytes().to_vec())
            }
            MachineCmd::RackTake(pos) => {
                let rack = self.racks.get_mut(&pos).ok_or("没有冷却架")?;
                Ok(rack.take(now).to_le_bytes().to_vec())
            }
            _ => Err("需要炉或架的操作".into()),
        }
    }

    /// 按位置排列的设备摘要。
    pub fn snapshot(&self) -> (Vec<FurnaceDiag>, Vec<RackDiag>) {
        let rows = self.loads.0.read().unwrap_or_else(|e| e.into_inner());
        let furnaces = rows
            .iter()
            .map(|(&pos, h)| {
                let f = &h.furnace;
                FurnaceDiag {
                    pos,
                    temp_deg: f.temp_deg(),
                    delivered: f.delivered(),
                    running: f.running(),
                    bricks: f.bricks(),
                    blocked: if h.node.is_none() {
                        Some("unformed".into())
                    } else {
                        f.blocked().map(|b| format!("{b:?}"))
                    },
                    energy_used: f.energy_used(),
                }
            })
            .collect();
        let racks = self
            .racks
            .iter()
            .map(|(&pos, r)| RackDiag {
                pos,
                cooling: r.cooling(),
                cooled: r.cooled(),
            })
            .collect();
        (furnaces, racks)
    }
}
