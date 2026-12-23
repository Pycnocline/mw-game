//! 催化熔炉站点：结构成形后建立单元，能量口登记成电网端子，拆散时状态按控制器位置保留。

use crate::catalyst_client::Forges;
use crate::catalyst_row::{CatalystIds, CatalystWait, Row};
use mw_endgame::catalyst_milestones::{Node, Nodes, NODE_COST};
use mw_machine::{Factory, SiteKind, SiteSpec};
use mw_power::ChargeMode;
use mw_structure::catalyst_forge_blueprint as blueprint;
use mw_structure::Formed;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, WorldEvent, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};

/// 本模块在电网端子里的名字。
const OWNER: &str = "catalyst_forge";

/// 一座成形熔炉的读数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CatalystReading {
    /// 是否有在制批次。
    pub running: bool,
    /// 完工批数。
    pub batches: u32,
    /// 汇聚度百分数；没装汇聚阵列时为 `None`。
    pub focus: Option<u8>,
    /// 没开工的原因。
    pub wait: Option<CatalystWait>,
    /// 累计喂入的催化液（毫升）。里程碑按它和完工批数算点。
    pub fed_ml: u64,
    /// 点了哪些节点、满汇聚开过多久。
    pub nodes: Nodes,
}

impl CatalystReading {
    /// 已得的里程碑点数。
    pub fn points(&self) -> u32 {
        self.nodes.earned(u64::from(self.batches), self.fed_ml)
    }

    /// 这个节点现在能不能点上或退掉。
    pub fn can_toggle(&self, node: Node) -> bool {
        self.nodes.has(node) || self.points() >= self.nodes.spent() + NODE_COST
    }
}

/// 没成形时保留的状态。
#[derive(Clone)]
pub(crate) struct Kept {
    pub unit: Vec<u8>,
    pub settled: u32,
    pub owed: u32,
    pub smelt: u8,
}

/// 催化熔炉站点。
pub struct CatalystSite {
    controller: Option<BlockId>,
    /// 口方块到它在 [`Row::hatches`] 里的序号。
    hatches: BTreeMap<BlockId, usize>,
    energy: BTreeMap<BlockId, u8>,
    array: Option<BlockId>,
    coils: BTreeMap<BlockId, u8>,
    tracked: BTreeSet<BlockPos>,
    pub(crate) forges: Forges,
    pub(crate) pending: BTreeMap<BlockPos, Kept>,
}

impl CatalystSite {
    /// 把熔炉客户端装进同一座工厂。
    pub fn install(factory: &mut Factory, blocks: &dyn BlockRegistry, ids: CatalystIds) -> Self {
        let forges = Forges {
            ids: std::sync::Arc::new(ids),
            ..Forges::default()
        };
        factory.plant.add_client(Box::new(forges.clone()));
        let id = |n: &str| blocks.lookup(n);
        // 顺序与 catalyst_row 里的口序号一致。
        let hatches = [
            blueprint::CATALYST_ITEM_IN,
            blueprint::CATALYST_ITEM_OUT,
            blueprint::CATALYST_FLUID_IN,
            blueprint::CATALYST_RESIDUE_OUT,
        ];
        Self {
            controller: id(blueprint::CATALYST_CONTROLLER),
            hatches: hatches
                .into_iter()
                .enumerate()
                .filter_map(|(i, n)| Some((id(n)?, i)))
                .collect(),
            energy: [6, 7]
                .into_iter()
                .filter_map(|n| Some((id(&blueprint::catalyst_energy_port_name(n))?, n)))
                .collect(),
            array: id(blueprint::CATALYST_ARRAY),
            coils: [6, 7]
                .into_iter()
                .filter_map(|n| Some((id(&blueprint::catalyst_coil_name(n))?, n)))
                .collect(),
            tracked: BTreeSet::new(),
            forges,
            pending: BTreeMap::new(),
        }
    }

    /// 蓝图 JSON，方块表缺方块时为空。
    pub fn blueprints(blocks: &dyn BlockRegistry) -> Vec<String> {
        blueprint::catalyst_forge_blueprints(blocks)
    }

    /// 某座熔炉（按控制器位置）的读数。没有成形返回 `None`。
    pub fn reading(&self, pos: BlockPos) -> Option<CatalystReading> {
        let rows = self.forges.rows.read().unwrap_or_else(|e| e.into_inner());
        rows.get(&pos).map(|r| CatalystReading {
            running: r.unit.forge().in_flight() > 0,
            batches: r.unit.forge().done,
            focus: (r.unit.forge().converge_array).then(|| (r.unit.focus_permille() / 10) as u8),
            wait: r.wait,
            fed_ml: r.unit.forge().consumed_ml,
            nodes: r.unit.nodes(),
        })
    }

    /// 点上或退掉 `pos` 处熔炉的一个节点。
    pub fn toggle_node(&mut self, pos: BlockPos, node: Node) -> bool {
        let mut rows = self.forges.rows.write().unwrap_or_else(|e| e.into_inner());
        rows.get_mut(&pos).is_some_and(|r| r.unit.toggle_node(node))
    }

    /// 在结构复检完成后更新熔炉。`formed` 回答某个控制器位置当前成形的结构。
    pub fn apply(
        &mut self,
        factory: &mut Factory,
        world: &dyn BlockAccess,
        events: &[WorldEvent],
        formed: impl Fn(BlockPos) -> Option<Formed>,
    ) {
        let Some(controller) = self.controller else {
            return;
        };
        if events.is_empty() {
            return;
        }
        let mut removed = BTreeSet::new();
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new } => {
                    if old == controller && new != controller {
                        self.tracked.remove(&pos);
                        removed.insert(pos);
                    }
                    if new == controller {
                        self.tracked.insert(pos);
                    }
                }
                WorldEvent::ChunkLoaded(c)
                    if mw_world::chunk_may_have(world, c, |b| b == controller) =>
                {
                    for x in 0..CHUNK_SIZE {
                        for y in 0..CHUNK_SIZE {
                            for z in 0..CHUNK_SIZE {
                                let p = c.origin().offset([x, y, z]);
                                if world.block(p) == Some(controller) {
                                    self.tracked.insert(p);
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
        let mut rows = self.forges.rows.write().unwrap_or_else(|e| e.into_inner());
        // 控制器被拆掉，炉里的状态随它一起没了。
        for pos in removed {
            rows.remove(pos);
            self.pending.remove(pos);
        }
        let mut keep = BTreeSet::new();
        let mut want = Vec::new();
        for &pos in &self.tracked {
            let Some(info) = formed(pos) else { continue };
            keep.insert(pos);
            let mut hatches = [None; 4];
            let mut power = None;
            for &(p, _) in &info.ports {
                let Some(block) = world.block(p) else {
                    continue;
                };
                if let Some(&i) = self.hatches.get(&block) {
                    hatches[i] = Some(p);
                }
                if let Some(&tier) = self.energy.get(&block) {
                    power = Some((p, tier));
                }
            }
            let array = info.cells.iter().any(|&p| {
                let block = world.block(p);
                block.is_some() && block == self.array
            });
            let coil = info
                .cells
                .iter()
                .find_map(|&p| self.coils.get(&world.block(p)?).copied());
            let row = rows.entry(pos).or_insert_with(|| {
                let mut row = Row::new(power.map_or(6, |(_, t)| t));
                row.unit.set_array(array);
                if let Some(kept) = self.pending.remove(&pos) {
                    if let Err(e) = row.unit.restore(&kept.unit) {
                        eprintln!("存档里 {pos:?} 的催化熔炉读不出，按新建处理：{e}");
                    }
                    (row.settled, row.owed, row.smelt) = (kept.settled, kept.owed, kept.smelt);
                }
                row
            });
            row.unit.set_array(array);
            // 区块流出时读不到线圈，保留原来的档位。
            row.coil = coil.unwrap_or(row.coil);
            for (hatch, at) in row.hatches.iter_mut().zip(hatches) {
                // 区块流出时读不到口方块，保留原来记下的位置。
                if at.is_some() {
                    hatch.set(at);
                }
            }
            if let Some((p, tier)) = power {
                // 零容量、不漏电的储能当电网节点锚，熔炉自己只做负载。
                let store = SiteKind::Store {
                    capacity: 0,
                    leak: 0,
                    charge: ChargeMode::FreeOnly,
                };
                let spec = SiteSpec {
                    tier,
                    width: 1,
                    priority: 0,
                    kind: store,
                };
                want.push((pos, p, spec));
            }
        }
        // 暂时不成形的炉把状态记下来，修好后接着走。
        let gone: Vec<BlockPos> = rows.keys().copied().filter(|p| !keep.contains(p)).collect();
        for pos in gone {
            if let Some(row) = rows.remove(&pos) {
                self.pending.insert(
                    pos,
                    Kept {
                        unit: row.unit.snapshot(),
                        settled: row.settled,
                        owed: row.owed,
                        smelt: row.smelt,
                    },
                );
            }
        }
        let terminals: Vec<(BlockPos, SiteSpec)> =
            want.iter().map(|&(_, p, spec)| (p, spec)).collect();
        factory.set_site_terminals_for(OWNER, &terminals);
        for (pos, p, _) in want {
            if let Some(row) = rows.get_mut(&pos) {
                row.index = factory.power.site_store(p);
            }
        }
    }

    /// 口机器晚于结构出现（读档、区块加载）时据位置补接句柄。
    pub fn relink(&mut self, factory: &Factory) {
        let mut rows = self.forges.rows.write().unwrap_or_else(|e| e.into_inner());
        for row in rows.values_mut() {
            for hatch in &mut row.hatches {
                hatch.relink(factory);
            }
        }
    }
}
