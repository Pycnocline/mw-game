//! 站点：跟踪控制器，按扫描结果登记或撤掉端子。

use super::client::{buffer_mu, Rows};
use super::row::{Outlet, PumpedReadout, Row};
use super::scan::Blocks;
use mw_machine::{Factory, SiteKind, SiteSpec};
use mw_power::{ChargeMode, SourceKind};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, World, WorldEvent, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};

/// 在电网端子里的名字。
const OWNER: &str = "pumped";
/// 与储能放电同级。
const PRIORITY: u8 = 2;

/// 全部抽水蓄能站。
pub struct PumpedSite {
    blocks: Blocks,
    tracked: BTreeSet<BlockPos>,
    pub(super) rows: Rows,
}

fn spec(unit: mw_gridstore::Unit) -> SiteSpec {
    let kind = if unit.pump {
        SiteKind::Store {
            capacity: buffer_mu(unit.tier),
            leak: 0,
            charge: ChargeMode::FreeOnly,
        }
    } else {
        SiteKind::Source {
            kind: SourceKind::Fuel,
            max_output: unit.port_cap,
        }
    };
    SiteSpec {
        tier: unit.tier,
        width: 1,
        priority: PRIORITY,
        kind,
    }
}

impl PumpedSite {
    /// 解析方块并把电网客户端装进工厂。
    pub fn install(factory: &mut Factory, blocks: &dyn BlockRegistry) -> Self {
        let rows = Rows::default();
        factory.plant.add_client(Box::new(rows.clone()));
        Self {
            blocks: Blocks::new(blocks),
            tracked: BTreeSet::new(),
            rows,
        }
    }

    fn observe(&mut self, world: &World, pos: BlockPos) {
        if self.blocks.controller.is_some() && world.block(pos) == self.blocks.controller {
            self.tracked.insert(pos);
        }
    }

    /// 在世界事件之后更新。`device_events` 用来发现控制器（可以不含纯地形区块），
    /// `events` 须是完整事件：水体与区块进出都会改变水库。
    pub fn apply(
        &mut self,
        factory: &mut Factory,
        world: &World,
        device_events: &[WorldEvent],
        events: &[WorldEvent],
    ) {
        for event in device_events {
            match *event {
                WorldEvent::BlockChanged { pos, .. } => self.observe(world, pos),
                WorldEvent::ChunkLoaded(c)
                    if mw_world::chunk_may_have(world, c, |b| {
                        Some(b) == self.blocks.controller
                    }) =>
                {
                    for x in 0..CHUNK_SIZE {
                        for y in 0..CHUNK_SIZE {
                            for z in 0..CHUNK_SIZE {
                                self.observe(world, c.origin().offset([x, y, z]));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        let relevant = events.iter().any(|e| match *e {
            WorldEvent::BlockChanged { old, new, .. } => {
                old != new && (self.blocks.matters(old) || self.blocks.matters(new))
            }
            _ => true,
        });
        if relevant && !self.tracked.is_empty() {
            self.refresh(factory, world);
        }
    }

    fn refresh(&mut self, factory: &mut Factory, world: &World) {
        // 控制器被换成别的方块才不再跟踪；区块卸下时仍记着。
        let controller = self.blocks.controller;
        let (mut units_used, mut water_used) = (BTreeSet::new(), BTreeSet::new());
        let mut next = BTreeMap::new();
        let mut want = Vec::new();
        for &ctl in &self.tracked {
            if world.block(ctl) != controller {
                continue;
            }
            let units = self.blocks.units(world, ctl, &mut units_used);
            if units.is_empty() {
                continue;
            }
            let Some(size) = self.blocks.reservoir(world, ctl, &mut water_used) else {
                continue;
            };
            want.extend(units.iter().map(|&(p, u)| (p, spec(u))));
            next.insert(ctl, (size, units));
        }
        self.tracked
            .retain(|&p| world.block(p).is_none_or(|b| Some(b) == controller));
        let retired = factory.set_site_terminals_for(OWNER, &want);
        let mut rows = self.rows.0.write().unwrap_or_else(|e| e.into_inner());
        // 撤下的端子里还存着的电记回原来的站。
        for (pos, energy) in retired {
            for row in rows.values_mut() {
                if row.pumps.iter().any(|o| o.pos == pos) {
                    row.inbox += energy;
                } else if row.turbines.iter().any(|o| o.pos == pos) {
                    row.outbox += energy;
                }
            }
        }
        for row in rows.values_mut() {
            row.pumps.clear();
            row.turbines.clear();
        }
        for (ctl, ((water, head), units)) in next {
            let row = rows.entry(ctl).or_insert_with(|| Row::new(water, head));
            row.resize(water, head);
            for (pos, unit) in units {
                let (list, index) = if unit.pump {
                    (&mut row.pumps, factory.power.site_store(pos))
                } else {
                    (&mut row.turbines, factory.power.site_source(pos))
                };
                list.extend(index.map(|index| Outlet { pos, unit, index }));
            }
        }
    }

    /// 控制器或已入网机组位置上的读数。
    pub fn readout(&self, factory: &Factory, pos: BlockPos) -> Option<PumpedReadout> {
        let rows = self.rows.0.read().unwrap_or_else(|e| e.into_inner());
        let owns = |r: &Row| r.pumps.iter().chain(&r.turbines).any(|o| o.pos == pos);
        let row = rows
            .get(&pos)
            .filter(|_| self.tracked.contains(&pos))
            .or_else(|| rows.values().find(|r| owns(r)));
        let grid = factory.plant.grid();
        match row {
            Some(r) => Some(r.readout(
                r.pumps.iter().map(|o| grid.stored(o.index)).sum(),
                r.turbines.iter().map(|o| grid.fuel(o.index)).sum(),
            )),
            // 放下了控制器但还没成形过。
            None => self
                .tracked
                .contains(&pos)
                .then(|| Row::new(0, 0).readout(0, 0)),
        }
    }
}
