//! 天体解析炉站点：结构成形后建立单元，能量口登记成电网端子，拆散时状态按控制器位置保留。

use crate::resolver_client::Resolvers;
use crate::resolver_parts::{ResolverIds, ResolverParts, Role};
use crate::resolver_row::{new_unit, PortCell, Row};
use mw_endgame::endgame_cls_structure_1::assemble_resolver;
use mw_endgame::resolver::{Blocked, Rings};
use mw_machine::{Factory, SiteKind, SiteSpec};
use mw_power::ChargeMode;
use mw_structure::resolver_blueprint::resolver_blueprints;
use mw_structure::Formed;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, WorldEvent, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};

/// 本模块在电网端子里的名字。
const OWNER: &str = "resolver";

/// 一座成形解析炉的读数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolverReading {
    /// 结构等级。
    pub level: u8,
    /// 三类环级别。
    pub rings: Rings,
    /// 是否有在制批次。
    pub running: bool,
    /// 完工批数。
    pub batches: u64,
    /// 已耗电，单位。
    pub spent_units: u64,
    /// 没开工的原因。
    pub blocked: Option<Blocked>,
    /// 产物出口还放不下的份数。
    pub owed: u64,
}

/// 没成形时保留的状态。
#[derive(Clone, Default)]
pub(crate) struct Kept {
    pub unit: Vec<u8>,
    pub owed: BTreeMap<u32, u64>,
}

/// 解析炉站点。
pub struct ResolverSite {
    parts: ResolverParts,
    tracked: BTreeSet<BlockPos>,
    pub(crate) furnaces: Resolvers,
    pub(crate) pending: BTreeMap<BlockPos, Kept>,
}

impl ResolverSite {
    /// 把解析炉客户端装进同一座工厂。
    pub fn install(factory: &mut Factory, blocks: &dyn BlockRegistry, ids: ResolverIds) -> Self {
        let furnaces = Resolvers {
            ids: std::sync::Arc::new(ids),
            ..Resolvers::default()
        };
        factory.plant.add_client(Box::new(furnaces.clone()));
        Self {
            parts: ResolverParts::new(blocks),
            tracked: BTreeSet::new(),
            furnaces,
            pending: BTreeMap::new(),
        }
    }

    /// 各结构等级的蓝图 JSON，方块表缺方块时为空。
    pub fn blueprints(blocks: &dyn BlockRegistry) -> Vec<String> {
        resolver_blueprints(blocks)
    }

    /// 某座解析炉（按控制器位置）的读数。没有成形返回 `None`。
    pub fn reading(&self, factory: &Factory, controller: BlockPos) -> Option<ResolverReading> {
        let rows = self.furnaces.rows.read().unwrap_or_else(|e| e.into_inner());
        rows.get(&controller).map(|r| ResolverReading {
            level: r.level,
            rings: r.unit.rings(),
            running: r.running(factory.plant.now_ms()),
            batches: r.unit.batches_done(),
            spent_units: r.unit.spent_milli() / 1000,
            blocked: r.blocked,
            owed: r.owed.values().sum(),
        })
    }

    fn observe(&mut self, pos: BlockPos, block: mw_world::BlockId) {
        if self.parts.controller(block).is_some() {
            self.tracked.insert(pos);
        }
    }

    /// 在结构复检完成后更新解析炉。`formed` 回答某个控制器位置当前成形的结构。
    pub fn apply(
        &mut self,
        factory: &mut Factory,
        world: &dyn BlockAccess,
        events: &[WorldEvent],
        formed: impl Fn(BlockPos) -> Option<Formed>,
    ) {
        if events.is_empty() || self.parts.is_empty() {
            return;
        }
        let mut removed = BTreeSet::new();
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new } => {
                    if old != new && self.parts.controller(old).is_some() {
                        self.tracked.remove(&pos);
                        removed.insert(pos);
                    }
                    self.observe(pos, new);
                }
                WorldEvent::ChunkLoaded(c)
                    if mw_world::chunk_may_have(world, c, |b| {
                        self.parts.controller(b).is_some()
                    }) =>
                {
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
        self.refresh(factory, world, &removed, formed);
    }

    fn refresh(
        &mut self,
        factory: &mut Factory,
        world: &dyn BlockAccess,
        removed: &BTreeSet<BlockPos>,
        formed: impl Fn(BlockPos) -> Option<Formed>,
    ) {
        let ids = self.furnaces.ids.clone();
        let now = factory.plant.now_ms();
        let mut rows = self
            .furnaces
            .rows
            .write()
            .unwrap_or_else(|e| e.into_inner());
        // 控制器被拆掉，炉里的状态随它一起没了。
        for pos in removed {
            rows.remove(pos);
            self.pending.remove(pos);
        }
        let mut keep = BTreeSet::new();
        for &pos in &self.tracked {
            let Some(level) = world.block(pos).and_then(|b| self.parts.controller(b)) else {
                continue;
            };
            let Some(info) = formed(pos) else { continue };
            let names: Vec<&str> = info
                .cells
                .iter()
                .chain((!info.cells.contains(&pos)).then_some(&pos))
                .filter_map(|&p| self.parts.name(world.block(p)?))
                .collect();
            let Ok(assembled) = assemble_resolver(&names) else {
                continue;
            };
            let ports: Vec<(Role, BlockPos)> = info
                .ports
                .iter()
                .filter_map(|&(p, _)| Some((self.parts.role(world.block(p)?)?, p)))
                .collect();
            keep.insert(pos);
            let row = rows.entry(pos).or_insert_with(|| {
                let mut row = Row {
                    unit: new_unit(level, assembled.rings, &ids),
                    level,
                    ports: Vec::new(),
                    owed: BTreeMap::new(),
                    blocked: None,
                };
                if let Some(kept) = self.pending.remove(&pos) {
                    if let Err(e) = row.unit.restore(&kept.unit) {
                        eprintln!("存档里 {pos:?} 的解析炉读不出，按新建处理：{e}");
                    }
                    row.owed = kept.owed;
                }
                row
            });
            row.unit.set_rings(assembled.rings);
            let same = row.ports.len() == ports.len()
                && row
                    .ports
                    .iter()
                    .zip(&ports)
                    .all(|(a, b)| (a.role, a.pos) == *b);
            if !same {
                row.ports = ports
                    .into_iter()
                    .map(|(r, p)| PortCell::new(r, p))
                    .collect();
            }
        }
        // 暂时不成形的炉把状态记下来，修好后接着走。
        let gone: Vec<BlockPos> = rows.keys().copied().filter(|p| !keep.contains(p)).collect();
        for pos in gone {
            if let Some(mut row) = rows.remove(&pos) {
                mw_power::PowerClient::step(&mut row.unit, now, &[]);
                for (item, n) in row.unit.take_products() {
                    *row.owed.entry(item).or_default() += n;
                }
                self.pending.insert(
                    pos,
                    Kept {
                        unit: row.unit.snapshot(),
                        owed: row.owed,
                    },
                );
            }
        }
        // 零容量、不漏电的储能当电网节点锚，解析炉自己只做负载。
        let want: Vec<(BlockPos, SiteSpec)> = rows
            .values()
            .flat_map(|r| r.ports.iter())
            .filter_map(|p| match p.role {
                Role::Power(tier) => Some((
                    p.pos,
                    SiteSpec {
                        tier,
                        width: 1,
                        priority: 0,
                        kind: SiteKind::Store {
                            capacity: 0,
                            leak: 0,
                            charge: ChargeMode::FreeOnly,
                        },
                    },
                )),
                _ => None,
            })
            .collect();
        factory.set_site_terminals_for(OWNER, &want);
        for row in rows.values_mut() {
            for p in &mut row.ports {
                if matches!(p.role, Role::Power(_)) {
                    p.index = factory.power.site_store(p.pos);
                }
            }
        }
    }

    /// 口机器晚于结构出现（读档、区块加载）时据位置补接句柄。
    pub fn relink(&mut self, factory: &Factory) {
        let mut rows = self
            .furnaces
            .rows
            .write()
            .unwrap_or_else(|e| e.into_inner());
        for row in rows.values_mut() {
            row.relink(factory);
        }
    }
}
