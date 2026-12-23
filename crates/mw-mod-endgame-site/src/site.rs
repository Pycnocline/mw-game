//! 收集器站点：跟踪收集器方块，登记电网端子，把单元产出交给宿主搬进机器输出。

use crate::client::{Collectors, Row};
use mw_endgame_grid::CollectorUnit;
use mw_machine::{Factory, SiteKind, SiteSpec};
use mw_power::{ChargeMode, Port, Power};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};

/// 收集器方块名。
pub const COLLECTOR_BLOCK: &str = "base:particle_collector";
/// 每个收集单元每秒用电（单位），取自 `mw-endgame-grid`，设计篇没给数，占位。
pub const UNIT_POWER: Power = mw_endgame_grid::collector::POWER_PER_UNIT;
/// 本模块在电网端子里的名字，与别的接线模块各管各的端子。
const OWNER: &str = "endgame_site";
/// 端子的能级：与终局机器同为五档（`shell_machines.json` 里收集器的机器档位）。
const TIER: u8 = 5;

/// 终局设备站点。
pub struct EndgameSite {
    block: Option<BlockId>,
    tracked: BTreeSet<BlockPos>,
    pub(crate) units: Collectors,
    /// 读档后还没有方块来认领的单元字节。
    pub(crate) pending: BTreeMap<BlockPos, Vec<u8>>,
}

impl EndgameSite {
    /// 把收集器客户端装进同一座工厂。方块表里没有收集器方块时站点不起作用。
    pub fn install(factory: &mut Factory, blocks: &dyn BlockRegistry) -> Self {
        let units = Collectors::default();
        factory.plant.add_client(Box::new(units.clone()));
        Self {
            block: blocks.lookup(COLLECTOR_BLOCK),
            tracked: BTreeSet::new(),
            units,
            pending: BTreeMap::new(),
        }
    }

    /// 当前在运转的收集器数。
    pub fn count(&self) -> usize {
        self.units
            .rows
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .len()
    }

    /// 某格收集器里已产出、还没搬走的份数与进度毫秒。
    pub fn reading(&self, pos: BlockPos) -> Option<(u64, u64)> {
        let rows = self.units.rows.read().unwrap_or_else(|e| e.into_inner());
        rows.get(&pos)
            .map(|r| (r.unit.made(), r.unit.progress_ms()))
    }

    fn observe(&mut self, pos: BlockPos, block: BlockId) {
        if Some(block) == self.block {
            self.tracked.insert(pos);
        }
    }

    /// 喂世界事件：收集器方块放下就建单元并登记端子，拆掉就撤掉。
    pub fn apply(&mut self, factory: &mut Factory, world: &World, events: &[WorldEvent]) {
        if events.is_empty() || self.block.is_none() {
            return;
        }
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new } => {
                    if old != new && Some(old) == self.block {
                        self.tracked.remove(&pos);
                    }
                    self.observe(pos, new);
                }
                WorldEvent::ChunkLoaded(c)
                    if mw_world::chunk_may_have(world, c, |b| Some(b) == self.block) =>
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
        self.refresh(factory);
    }

    fn refresh(&mut self, factory: &mut Factory) {
        let mut rows = self.units.rows.write().unwrap_or_else(|e| e.into_inner());
        rows.retain(|pos, _| self.tracked.contains(pos));
        for &pos in &self.tracked {
            if rows.contains_key(&pos) {
                continue;
            }
            // 端口在每次求解前由客户端换成真的，这里的只是占位。
            let mut unit = CollectorUnit::new(
                Port {
                    node: 0,
                    tier: TIER,
                    width: 1,
                    seq: 0,
                },
                1,
            );
            if let Some(bytes) = self.pending.remove(&pos) {
                if let Err(e) = unit.restore(&bytes) {
                    eprintln!("存档里 {pos:?} 的微粒收集器读不出，按新建处理：{e}");
                }
            }
            rows.insert(
                pos,
                Row {
                    unit,
                    index: None,
                    ready: false,
                },
            );
        }
        // 零容量、不漏电、只收免费电源余电的储能当锚点，收集器自己只做负载。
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
        let want: Vec<(BlockPos, SiteSpec)> = rows.keys().map(|&p| (p, spec)).collect();
        factory.set_site_terminals_for(OWNER, &want);
        for (pos, row) in rows.iter_mut() {
            row.index = factory.power.site_store(*pos);
        }
    }

    /// 把各格单元里已产出的微粒交给宿主：`put(位置, 份数)` 返回实际放进输出缓冲的份数，
    /// 放不下的留在单元里。每次推进之后与读档之后调用。
    pub fn drain(&mut self, mut put: impl FnMut(BlockPos, u64) -> u64) {
        let mut rows = self.units.rows.write().unwrap_or_else(|e| e.into_inner());
        for (&pos, row) in rows.iter_mut() {
            let made = row.unit.made();
            if made > 0 {
                let kept = put(pos, made).min(made);
                row.unit.take_up_to(kept);
            }
        }
    }
}
