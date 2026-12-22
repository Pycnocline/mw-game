//! 阵列站点：跟踪控制器，按结构识别结果登记或撤掉电网储能，并在改建与失效时保留存量。

use crate::parts::{Part, Parts};
use mw_machine::{Factory, SiteKind, SiteSpec};
use mw_power::{ChargeMode, Energy};
use mw_structure::Formed;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, WorldEvent, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};

/// 储能在电网里的优先序号，与储能柜一致。
const PRIORITY: u8 = 2;
/// 本模块在电网端子里的名字，与别的接线模块各管各的端子。
const OWNER: &str = "storage";
/// 毫单位每单位。
const MILLI: u64 = 1000;

/// 储能阵列站点。
pub struct StorageSite {
    parts: Parts,
    tracked: BTreeSet<BlockPos>,
    /// 当前入网的阵列：控制器位置到它的电网端子位置。
    pub(crate) rows: BTreeMap<BlockPos, BlockPos>,
    /// 没有入网的存量（读档后等结构成形，或结构暂时失效），毫单位。
    pub(crate) pending: BTreeMap<BlockPos, Energy>,
}

impl StorageSite {
    /// 在方块表里解析部件。
    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        Self {
            parts: Parts::new(blocks),
            tracked: BTreeSet::new(),
            rows: BTreeMap::new(),
            pending: BTreeMap::new(),
        }
    }

    /// 蓝图 JSON，方块表缺少任一方块时不给，旧宿主照常运行。
    pub fn blueprint(blocks: &dyn BlockRegistry) -> Option<String> {
        mw_structure::array_blueprint::array_block_names()
            .iter()
            .all(|n| blocks.lookup(n).is_some())
            .then(mw_structure::array_blueprint::array_blueprint_json)
    }

    /// 当前入网的阵列数。
    pub fn count(&self) -> usize {
        self.rows.len()
    }

    fn observe(&mut self, pos: BlockPos, block: mw_world::BlockId) {
        if Some(block) == self.parts.controller {
            self.tracked.insert(pos);
        }
    }

    /// 在结构复检完成后更新阵列。`formed` 回答某个控制器位置当前成形的结构。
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
                    if old != new && Some(old) == self.parts.controller {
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
        self.refresh(factory, world, formed);
    }

    /// 一座成形阵列的电网描述：端子位置与规格，没有真口或没有够档的单元时不入网。
    fn describe(&self, world: &dyn BlockAccess, info: &Formed) -> Option<(BlockPos, SiteSpec)> {
        let parts: Vec<(BlockPos, Part)> = info
            .cells
            .iter()
            .filter_map(|&p| Some((p, self.parts.part(world.block(p)?)?)))
            .collect();
        let shell = parts
            .iter()
            .filter_map(|(_, p)| match p {
                Part::Shell(t) => Some(*t),
                _ => None,
            })
            .min()
            .unwrap_or(0);
        let (mut capacity, mut leak) = (0u64, 0u64);
        for (_, p) in &parts {
            if let Part::Cell {
                min_shell,
                capacity_units,
                leak: cell_leak,
            } = p
            {
                if *min_shell <= shell {
                    capacity += capacity_units * MILLI;
                    leak += cell_leak;
                }
            }
        }
        let (at, tier, width) = parts
            .iter()
            .filter_map(|&(p, part)| match part {
                Part::Port { tier, width } => Some((p, tier, width)),
                _ => None,
            })
            .min_by_key(|&(p, _, _)| p)?;
        (capacity > 0).then_some((
            at,
            SiteSpec {
                tier,
                width,
                priority: PRIORITY,
                kind: SiteKind::Store {
                    capacity,
                    leak,
                    charge: ChargeMode::FreeOnly,
                },
            },
        ))
    }

    fn refresh(
        &mut self,
        factory: &mut Factory,
        world: &dyn BlockAccess,
        formed: impl Fn(BlockPos) -> Option<Formed>,
    ) {
        // 先读出现有储能里的存量，换规格或撤掉时按控制器位置带走。
        let mut held: BTreeMap<BlockPos, Energy> = BTreeMap::new();
        for (&ctl, &at) in &self.rows {
            if let Some(i) = factory.power.site_store(at) {
                held.insert(ctl, factory.plant.grid().stored(i));
            }
        }
        let mut next: BTreeMap<BlockPos, (BlockPos, SiteSpec)> = BTreeMap::new();
        for &ctl in &self.tracked {
            if world.block(ctl) != self.parts.controller {
                continue;
            }
            let Some(info) = formed(ctl) else { continue };
            if let Some(d) = self.describe(world, &info) {
                next.insert(ctl, d);
            }
        }
        let want: Vec<(BlockPos, SiteSpec)> = next.values().copied().collect();
        factory.set_site_terminals_for(OWNER, &want);
        for (&ctl, &(at, _)) in &next {
            let parked = self.pending.remove(&ctl);
            let energy = held.remove(&ctl).or(parked);
            if let (Some(e), Some(i)) = (energy, factory.power.site_store(at)) {
                factory.plant.grid_mut().set_stored(i, e);
            }
        }
        // 没有入网的存量留在待接手表，修好结构后接回。
        self.pending.extend(held);
        self.rows = next.into_iter().map(|(c, (at, _))| (c, at)).collect();
    }
}
