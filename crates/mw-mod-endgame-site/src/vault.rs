//! 分层储能塔站点：核心成形后，把第一个能量口登记成电网储能，容量按层数，存量按核心位置保留。

use crate::vault_parts::VaultParts;
use mw_endgame::endgame_cls_structure_2::vault::{
    layers_from_placed, missing_stabilizers, STABILIZER_OFFSETS,
};
use mw_endgame::vault_tower::capacity_units;
use mw_machine::{Factory, SiteKind, SiteSpec};
use mw_power::{ChargeMode, Energy};
use mw_structure::vault_blueprint::{vault_blueprint, VAULT_MAX_LAYERS};
use mw_structure::Formed;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, WorldEvent, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};

/// 储能塔在电网里的优先序号，与储能柜、储能阵列一致。
const PRIORITY: u8 = 2;
/// 本模块在电网端子里的名字，与收集器的端子各管各的。
const OWNER: &str = "vault_tower";
/// 毫单位每单位。
const MILLI: u64 = 1000;

/// 一座成形塔的状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TowerStatus {
    /// 在电网里运转。
    Active,
    /// 缺稳定器：停止输入输出，存量保留。带缺失的坐标。
    MissingStabilizers(Vec<[i32; 3]>),
    /// 存量高于当前层数的容量（拆了层）：停止输入输出，存量保留，要先把层放回去再放电。
    /// 带需要放出的单位数。
    Overfull(u64),
}

/// 一座成形塔的读数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TowerReading {
    /// 层数。
    pub layers: u8,
    /// 容量，单位。
    pub capacity: u64,
    /// 存量，单位（运转中取电网里的，停止时取保留的）。
    pub stored: u64,
    /// 状态。
    pub status: TowerStatus,
}

/// 一座成形塔的描述结果：可入网时给端子位置、规格、层数与容量，要停止时给读数。
type Described = Option<Result<(BlockPos, SiteSpec, u8, u64), TowerReading>>;

/// 储能塔站点。
pub struct VaultSite {
    parts: VaultParts,
    tracked: BTreeSet<BlockPos>,
    /// 当前入网的塔：核心位置到它的电网端子位置。
    pub(crate) rows: BTreeMap<BlockPos, BlockPos>,
    /// 没有入网的存量（读档后等结构成形，或塔暂时停止），毫单位。
    pub(crate) pending: BTreeMap<BlockPos, Energy>,
    /// 成形但没有入网的塔的读数（缺稳定器、超额）。
    stopped: BTreeMap<BlockPos, TowerReading>,
    /// 入网塔的层数与容量，读数用。
    live: BTreeMap<BlockPos, (u8, u64)>,
}

impl VaultSite {
    /// 在方块表里解析部件。
    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        Self {
            parts: VaultParts::new(blocks),
            tracked: BTreeSet::new(),
            rows: BTreeMap::new(),
            pending: BTreeMap::new(),
            stopped: BTreeMap::new(),
            live: BTreeMap::new(),
        }
    }

    /// 蓝图 JSON，方块表缺少任一方块时不给，旧宿主照常运行。
    pub fn blueprint(blocks: &dyn BlockRegistry) -> Option<String> {
        vault_blueprint(blocks)
    }

    /// 是不是储能塔的部件方块。宿主据此让塔占到的区块常驻。
    pub fn is_part(&self, b: mw_world::BlockId) -> bool {
        self.parts.is_part(b)
    }

    /// 当前入网的塔数。
    pub fn count(&self) -> usize {
        self.rows.len()
    }

    /// 某座塔（按核心位置）的读数：层数、容量、存量与状态。没有成形的塔返回 `None`。
    pub fn reading(&self, factory: &Factory, core: BlockPos) -> Option<TowerReading> {
        if let Some(&at) = self.rows.get(&core) {
            let &(layers, capacity) = self.live.get(&core)?;
            let held = factory.power.site_store(at)?;
            return Some(TowerReading {
                layers,
                capacity,
                stored: factory.plant.grid().stored(held) / MILLI,
                status: TowerStatus::Active,
            });
        }
        self.stopped.get(&core).cloned()
    }

    fn observe(&mut self, pos: BlockPos, block: mw_world::BlockId) {
        if Some(block) == self.parts.core {
            self.tracked.insert(pos);
        }
    }

    /// 在结构复检完成后更新储能塔。`formed` 回答某个核心位置当前成形的结构。
    pub fn apply(
        &mut self,
        factory: &mut Factory,
        world: &dyn BlockAccess,
        events: &[WorldEvent],
        formed: impl Fn(BlockPos) -> Option<Formed>,
    ) {
        if events.is_empty() || self.parts.core.is_none() {
            return;
        }
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new } => {
                    if old != new && Some(old) == self.parts.core {
                        self.tracked.remove(&pos);
                    }
                    self.observe(pos, new);
                }
                WorldEvent::ChunkLoaded(c)
                    if mw_world::chunk_may_have(world, c, |b| Some(b) == self.parts.core) =>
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
        self.refresh(factory, world, formed);
    }

    /// 从核心往上数层：从第 1 层起连续的层号；不连续时只算连续的那一段。
    fn layers_at(&self, world: &dyn BlockAccess, core: BlockPos) -> Option<u8> {
        let placed: Vec<u8> = (1..=VAULT_MAX_LAYERS)
            .map_while(|n| {
                let b = world.block(core.offset([0, i32::from(n), 0]))?;
                (self.parts.layer(b) == Some(n)).then_some(n)
            })
            .collect();
        layers_from_placed(&placed)
    }

    /// 一座成形塔的描述：第一个能量口（按位置排序）的端子规格与读数，塔本身有效但要停止时返回读数。
    fn describe(
        &self,
        world: &dyn BlockAccess,
        core: BlockPos,
        info: &Formed,
        held: Energy,
    ) -> Described {
        let layers = self.layers_at(world, core)?;
        let capacity = capacity_units(layers);
        let present: Vec<[i32; 3]> = STABILIZER_OFFSETS
            .iter()
            .map(|o| [core.x + o[0], core.y + o[1], core.z + o[2]])
            .filter(|&[x, y, z]| {
                world
                    .block(BlockPos::new(x, y, z))
                    .is_some_and(|b| self.parts.is_stabilizer(b))
            })
            .collect();
        let missing = missing_stabilizers([core.x, core.y, core.z], &present);
        let stored = held.div_ceil(MILLI);
        let stop = |status| {
            Err(TowerReading {
                layers,
                capacity,
                stored,
                status,
            })
        };
        if !missing.is_empty() {
            return Some(stop(TowerStatus::MissingStabilizers(missing)));
        }
        if held > capacity * MILLI {
            return Some(stop(TowerStatus::Overfull(stored - capacity)));
        }
        let (at, tier) = info
            .ports
            .iter()
            .filter_map(|&(p, _)| Some((p, self.parts.port_tier(world.block(p)?)?)))
            .min_by_key(|&(p, _)| p)?;
        Some(Ok((
            at,
            SiteSpec {
                tier,
                width: 1,
                priority: PRIORITY,
                kind: SiteKind::Store {
                    capacity: capacity * MILLI,
                    leak: 0,
                    charge: ChargeMode::FreeOnly,
                },
            },
            layers,
            capacity,
        )))
    }

    fn refresh(
        &mut self,
        factory: &mut Factory,
        world: &dyn BlockAccess,
        formed: impl Fn(BlockPos) -> Option<Formed>,
    ) {
        // 先读出现有储能里的存量，换规格或撤掉时按核心位置带走。
        let mut held: BTreeMap<BlockPos, Energy> = BTreeMap::new();
        for (&core, &at) in &self.rows {
            if let Some(i) = factory.power.site_store(at) {
                held.insert(core, factory.plant.grid().stored(i));
            }
        }
        let mut next: BTreeMap<BlockPos, (BlockPos, SiteSpec)> = BTreeMap::new();
        let mut live = BTreeMap::new();
        let mut stopped = BTreeMap::new();
        for &core in &self.tracked {
            if world.block(core) != self.parts.core {
                continue;
            }
            let Some(info) = formed(core) else { continue };
            let e = held.get(&core).or(self.pending.get(&core)).copied();
            match self.describe(world, core, &info, e.unwrap_or(0)) {
                Some(Ok((at, spec, layers, capacity))) => {
                    next.insert(core, (at, spec));
                    live.insert(core, (layers, capacity));
                }
                Some(Err(reading)) => {
                    stopped.insert(core, reading);
                }
                None => {}
            }
        }
        let want: Vec<(BlockPos, SiteSpec)> = next.values().copied().collect();
        factory.set_site_terminals_for(OWNER, &want);
        for (&core, &(at, _)) in &next {
            let parked = self.pending.remove(&core);
            let energy = held.remove(&core).or(parked);
            if let (Some(e), Some(i)) = (energy, factory.power.site_store(at)) {
                factory.plant.grid_mut().set_stored(i, e);
            }
        }
        // 没有入网的存量留在待接手表，结构修好后接回。
        self.pending.extend(held);
        self.rows = next.into_iter().map(|(c, (at, _))| (c, at)).collect();
        self.live = live;
        self.stopped = stopped;
    }
}
