//! 成形设备的站点：跟踪控制器、按结构识别结果建立或撤掉设备，并把发电口登记成电网的发电源。

use crate::client::{Outlet, Plant, Plants};
use crate::device::Ids;
use crate::kind::{port_rating, Kind};
use crate::patches::Patches;
use crate::port_blocks::PortBlocks;
use crate::ports::{Ports, Role};
use crate::screens::Screens;
use crate::well::{Magnets, Well};
use mw_machine::{Factory, SiteKind, SiteSpec};
use mw_power::{ChargeMode, MAX_TIER};
use mw_structure::Formed;
use mw_world::glow::Glow;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, WorldEvent, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};

/// 发电口在电网里的优先序号，与燃料发电机一致。
const PRIORITY: u8 = 3;

/// 存档里读回、等结构成形后接手的设备。
pub(crate) struct Saved {
    pub kind: Kind,
    pub bytes: Vec<u8>,
    pub last_ms: u64,
    pub buffered: Vec<u64>,
}

/// 大型发电设备站点。
pub struct PowerPlantSite {
    pub(crate) console: Option<BlockId>,
    pub(crate) screens: Screens,
    plume: Option<BlockId>,
    /// 冷却塔汽口。
    pub(crate) mouths: Patches,
    controllers: BTreeMap<BlockId, (Kind, u8)>,
    pub(crate) port_blocks: PortBlocks,
    tracked: BTreeSet<BlockPos>,
    well: Well,
    magnets: Magnets,
    changed: BTreeSet<BlockPos>,
    /// 部件方块（本名、待机、运转三个编号）到它的三种外观。
    pub(crate) glows: BTreeMap<BlockId, Glow>,
    /// 当前不是本名外观的部件位置：设备不成形了要换回本名。
    pub(crate) dressed: BTreeSet<BlockPos>,
    pub(crate) plants: Plants,
    pub(crate) pending: BTreeMap<BlockPos, Saved>,
}

impl PowerPlantSite {
    /// 把设备客户端装进同一座工厂。`ids` 把稳定键换成宿主里的编号，见 [`Ids::resolve`]。
    pub fn install(factory: &mut Factory, blocks: &dyn BlockRegistry, ids: Ids) -> Self {
        let plants = Plants {
            ids: std::sync::Arc::new(ids),
            ..Plants::default()
        };
        factory.plant.add_client(Box::new(plants.clone()));
        Self {
            console: blocks.lookup(crate::station::CONSOLE_BLOCK),
            screens: Screens::new(blocks),
            plume: blocks.lookup(crate::spectacle::PLUME_BLOCK),
            mouths: Patches::default(),
            controllers: Kind::lookup(blocks),
            port_blocks: PortBlocks::new(blocks),
            tracked: BTreeSet::new(),
            well: Well::new(blocks),
            magnets: Magnets::new(blocks),
            changed: BTreeSet::new(),
            glows: Kind::glow_parts()
                .iter()
                .filter_map(|n| mw_world::glow::glow_of(blocks, n))
                .flat_map(|g| [(g.base, g), (g.ready, g), (g.lit, g)])
                .collect(),
            dressed: BTreeSet::new(),
            plants,
            pending: BTreeMap::new(),
        }
    }

    /// 这个世界里认得的设备的蓝图 JSON，方块表缺少任一方块的设备不给，旧宿主照常运行。
    pub fn blueprints(blocks: &dyn BlockRegistry) -> Vec<String> {
        mw_structure::power_plants::power_plant_blueprints()
            .into_iter()
            .filter(|p| p.blocks.iter().all(|n| blocks.lookup(n).is_some()))
            .map(|p| p.json)
            .collect()
    }

    fn observe(&mut self, pos: BlockPos, block: BlockId) {
        self.screens.observe(pos, block);
        self.mouths.observe(pos, self.plume == Some(block));
        if self.controllers.contains_key(&block) {
            self.tracked.insert(pos);
        }
        match self.glows.get(&block) {
            Some(g) if block != g.base => self.dressed.insert(pos),
            _ => self.dressed.remove(&pos),
        };
    }

    /// 在结构复检完成后更新设备。`formed` 回答某个控制器位置当前成形的结构。
    pub fn apply(
        &mut self,
        factory: &mut Factory,
        world: &dyn BlockAccess,
        events: &[WorldEvent],
        formed: impl Fn(BlockPos) -> Option<Formed>,
    ) {
        if events.is_empty() {
            return;
        }
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new } => {
                    self.changed.insert(pos);
                    if old != new && self.controllers.contains_key(&old) {
                        self.tracked.remove(&pos);
                    }
                    self.observe(pos, new);
                }
                WorldEvent::ChunkLoaded(c) => {
                    for x in 0..CHUNK_SIZE {
                        for y in 0..CHUNK_SIZE {
                            for z in 0..CHUNK_SIZE {
                                let p = c.origin().offset([x, y, z]);
                                if let Some(b) = world.block(p) {
                                    self.observe(p, b);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        self.screens.regroup();
        self.mouths.regroup();
        self.refresh(factory, world, formed);
        self.changed.clear();
    }

    fn refresh(
        &mut self,
        factory: &mut Factory,
        world: &dyn BlockAccess,
        formed: impl Fn(BlockPos) -> Option<Formed>,
    ) {
        let now = factory.plant.now_ms();
        let mut rows = self.plants.rows.write().unwrap_or_else(|e| e.into_inner());
        let mut keep = BTreeSet::new();
        let mut refill: Vec<(BlockPos, Vec<u64>)> = Vec::new();
        for &pos in &self.tracked {
            let Some(&(kind, tier)) = world.block(pos).and_then(|b| self.controllers.get(&b))
            else {
                continue;
            };
            let Some(info) = formed(pos) else { continue };
            let ports: Vec<(Role, BlockPos)> = info
                .ports
                .iter()
                .filter_map(|&(p, _)| Some((self.port_blocks.role(world.block(p)?)?, p)))
                .collect();
            let mut ports = ports;
            if kind == Kind::Turbine {
                ports.push((Role::Controller, pos));
            }
            let ports = Ports::new(ports);
            if !kind.ready(&ports) {
                continue;
            }
            let outlets: Vec<Outlet> = ports
                .list()
                .filter_map(|(r, p)| match r {
                    Role::Power(t) => Some(Outlet {
                        pos: p,
                        tier: t.min(tier).min(MAX_TIER),
                        index: None,
                        port: None,
                    }),
                    _ => None,
                })
                .collect();
            keep.insert(pos);
            let facing = info.facing;
            match rows.get_mut(&pos) {
                Some(plant) if plant.kind == kind => {
                    plant.ports = ports;
                    plant.outlets = outlets;
                    plant.turn = facing as u8;
                    plant.cells.clone_from(&info.cells);
                }
                _ => {
                    let (device, last_ms) = match self.pending.remove(&pos) {
                        Some(s) if s.kind == kind => match kind.restore(&s.bytes) {
                            Some(d) => {
                                refill.push((pos, s.buffered));
                                (d, s.last_ms.min(now))
                            }
                            None => (kind.new_device(tier), now),
                        },
                        _ => (kind.new_device(tier), now),
                    };
                    rows.insert(
                        pos,
                        Plant {
                            kind,
                            device,
                            ports,
                            outlets,
                            turn: facing as u8,
                            last_ms,
                            granted: 0,
                            cells: info.cells.clone(),
                            lit_until: 0,
                            generating_until: 0,
                            active: false,
                            full: false,
                            meter: Default::default(),
                        },
                    );
                }
            }
            if kind == Kind::Fusion {
                if let Some(plant) = rows.get_mut(&pos) {
                    self.magnets.sync(plant.device.as_mut(), world, pos, facing);
                }
            }
            if kind == Kind::Fission {
                if let Some(plant) = rows.get_mut(&pos) {
                    self.well
                        .sync(plant.device.as_mut(), world, pos, facing, &self.changed);
                }
            }
        }
        rows.retain(|pos, _| keep.contains(pos));
        let want: Vec<(BlockPos, SiteSpec)> = rows
            .values()
            .flat_map(|p| {
                p.outlets.iter().map(move |o| {
                    (
                        o.pos,
                        SiteSpec {
                            tier: o.tier,
                            width: 1,
                            priority: PRIORITY,
                            kind: if p.kind.is_load() {
                                // 负载设备的口只要一个电网节点当锚点：零容量、不漏电、只收免费电源的余电。
                                SiteKind::Store {
                                    capacity: 0,
                                    leak: 0,
                                    charge: ChargeMode::FreeOnly,
                                }
                            } else {
                                SiteKind::Source {
                                    kind: p.kind.source_kind(),
                                    max_output: port_rating(o.tier),
                                }
                            },
                        },
                    )
                })
            })
            .collect();
        factory.set_site_terminals_for("powerplant", &want);
        for plant in rows.values_mut() {
            for o in &mut plant.outlets {
                o.index = if plant.kind.is_load() {
                    factory.power.site_store(o.pos)
                } else {
                    factory.power.site_source(o.pos)
                };
            }
        }
        // 刚从存档接手的设备把发电缓冲装回去，按口的顺序，装不下的丢弃。
        for (pos, buffered) in refill {
            let Some(plant) = rows.get(&pos).filter(|p| !p.kind.is_load()) else {
                continue;
            };
            for (o, mu) in plant.outlets.iter().zip(buffered) {
                if let Some(i) = o.index {
                    let room = o.buffer().saturating_sub(factory.plant.grid().fuel(i));
                    factory.plant.grid_mut().add_fuel(i, mu.min(room));
                }
            }
        }
    }

    /// 口机器晚于结构出现（读档、区块加载）时据位置补接句柄，并给新接上的口开容量。
    pub fn relink(&mut self, factory: &Factory) {
        let mut rows = self.plants.rows.write().unwrap_or_else(|e| e.into_inner());
        for plant in rows.values_mut() {
            let fresh = plant.ports.relink(factory);
            for (role, pos) in fresh {
                plant
                    .kind
                    .open_port(role, pos, &plant.ports, &self.plants.ids);
            }
        }
    }
}
