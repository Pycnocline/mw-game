//! 机器面件：贴在机器或箱子一个面上的推送件，和相邻方块之间按固定 250 毫秒一拍搬运物品。
//!
//! 搬运规则在 `mw_logistics::logistics_machine_covers`，本模块只做接线：记着哪一格的哪个面
//! 贴了什么、世界变了就重新找两端的存储、把运行集挂到工厂时钟上。货物只在两个存储之间
//! 一手交一手，接收方放不下的退回来源，没有在途状态，所以重建不会丢货。

use super::containers::ChestAccess;
use mw_logistics::client::Shared;
use mw_logistics::logistics_machine_covers::{Direction, PushCover, MAX_COVER_TIER, TICK_MS};
use mw_logistics::store::ItemStore;
use mw_machine::Factory;
use mw_power::{LoadReq, Power, PowerClient};
use mw_world::{BlockPos, World, WorldEvent};
use std::collections::BTreeMap;
use std::sync::Arc;

mod meter;
mod save;

pub use meter::METER_INTERVAL_MS;
pub use mw_logistics::logistics_machine_covers::MeterMode;

/// 一个格子有六个面：0 为 +x，1 为 -x，2 为 +y，3 为 -y，4 为 +z，5 为 -z。
pub const FACES: u8 = 6;
/// 一个推送件的白名单最多几项。
pub const WHITELIST_MAX: usize = 9;

const STEP: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// 一个推送件的设置。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoverCfg {
    /// 级别 0 至 3。
    pub tier: u8,
    /// 从机器推出，或从邻格拉入。
    pub pull: bool,
    /// 放行的物品编号；空表示不限。
    pub keys: Vec<u32>,
    /// 定量件：对哪种物品、按什么模式；有它时本件是定量件，级别与白名单不起作用。
    pub meter: Option<(u32, MeterMode)>,
}

/// 设置被拒绝的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverError {
    /// 面序号不在 0 至 5。
    BadFace,
    /// 级别高于 3。
    BadTier,
    /// 白名单项数超过上限。
    TooMany,
    /// 定量件的数不合规则。
    BadMeter,
}

struct Run {
    key: (BlockPos, u8),
    pull: bool,
    cover: PushCover,
    meter: Option<(u32, MeterMode, u64)>,
    host: Shared<dyn ItemStore>,
    other: Shared<dyn ItemStore>,
}

#[derive(Default)]
struct RunSet(Vec<Run>);

struct SharedRuns(Shared<RunSet>);

impl PowerClient for SharedRuns {
    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        Vec::new()
    }

    fn next_event_ms(&self, _now_ms: u64) -> Option<u64> {
        let set = self.0.read().unwrap_or_else(|e| e.into_inner());
        set.0
            .iter()
            .map(|r| r.meter.map_or(r.cover.next_ms(), |m| m.2))
            .min()
    }

    fn step(&mut self, now_ms: u64, _granted: &[Power]) {
        let mut set = self.0.write().unwrap_or_else(|e| e.into_inner());
        for run in &mut set.0 {
            let mut host = run.host.write().unwrap_or_else(|e| e.into_inner());
            let mut other = run.other.write().unwrap_or_else(|e| e.into_inner());
            match &mut run.meter {
                None => {
                    run.cover.run(now_ms, &mut *host, &mut *other);
                }
                Some((item, mode, next)) => {
                    while *next <= now_ms {
                        *next += METER_INTERVAL_MS;
                        if run.pull {
                            meter::act(*mode, *item, &mut *other, &mut *host);
                        } else {
                            meter::act(*mode, *item, &mut *host, &mut *other);
                        }
                    }
                }
            }
        }
    }
}

/// 世界里所有贴着的机器面件。
pub struct Covers {
    cfg: BTreeMap<(BlockPos, u8), CoverCfg>,
    runs: Shared<RunSet>,
    touched: Vec<BlockPos>,
    item_count: u32,
    dirty: bool,
}

impl Covers {
    /// 把运行集挂到工厂时钟上。
    pub fn new(factory: &mut Factory, item_count: usize) -> Self {
        let runs: Shared<RunSet> = Arc::default();
        factory.plant.add_client(Box::new(SharedRuns(runs.clone())));
        Self {
            cfg: BTreeMap::new(),
            runs,
            touched: Vec::new(),
            item_count: item_count as u32,
            dirty: false,
        }
    }

    /// 校验一个设置，不改任何状态。
    pub fn check(face: u8, cfg: &CoverCfg) -> Result<(), CoverError> {
        if face >= FACES {
            Err(CoverError::BadFace)
        } else if cfg.tier > MAX_COVER_TIER {
            Err(CoverError::BadTier)
        } else if cfg.keys.len() > WHITELIST_MAX {
            Err(CoverError::TooMany)
        } else if cfg.meter.is_some_and(|(_, m)| !m.valid()) {
            Err(CoverError::BadMeter)
        } else {
            Ok(())
        }
    }

    /// 在 `pos` 的 `face` 面贴上（或换掉）一个推送件。
    pub fn set(&mut self, pos: BlockPos, face: u8, cfg: CoverCfg) -> Result<(), CoverError> {
        Self::check(face, &cfg)?;
        self.cfg.insert((pos, face), cfg);
        self.dirty = true;
        Ok(())
    }

    /// 取下一个面上的推送件，返回它原来的设置。
    pub fn remove(&mut self, pos: BlockPos, face: u8) -> Option<CoverCfg> {
        let old = self.cfg.remove(&(pos, face));
        self.dirty |= old.is_some();
        old
    }

    /// 一个面上的推送件设置。
    pub fn get(&self, pos: BlockPos, face: u8) -> Option<&CoverCfg> {
        self.cfg.get(&(pos, face))
    }

    /// 一格上贴着的全部推送件，按面序号排。
    pub fn at(&self, pos: BlockPos) -> impl Iterator<Item = (u8, &CoverCfg)> {
        self.cfg
            .range((pos, 0)..=(pos, FACES))
            .map(|((_, f), c)| (*f, c))
    }

    /// 这一格上有没有面件。
    pub fn has(&self, pos: BlockPos) -> bool {
        self.at(pos).next().is_some()
    }

    /// 世界事件：宿主格或它邻格的方块变了、区块载入了，都要重新找两端。
    pub fn note(&mut self, events: &[WorldEvent]) {
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, .. } => {
                    let near = std::iter::once(pos).chain(STEP.iter().map(|s| pos.offset(*s)));
                    if near.into_iter().any(|p| self.has(p)) {
                        self.touched.push(pos);
                        self.dirty = true;
                    }
                }
                WorldEvent::ChunkLoaded(_) => self.dirty = !self.cfg.is_empty() || self.dirty,
                _ => {}
            }
        }
    }

    /// 有变化才重建运行集，没变的件沿用原来的拍点。宿主格已经不是机器也不是箱子的面件取消。
    pub fn rebuild<C: ChestAccess>(&mut self, world: &World, factory: &Factory, chests: &mut C) {
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        let touched = std::mem::take(&mut self.touched);
        let host_gone: Vec<(BlockPos, u8)> = self
            .cfg
            .keys()
            .filter(|(p, _)| touched.contains(p) && !is_end(factory, chests, world, *p))
            .copied()
            .collect();
        for key in host_gone {
            self.cfg.remove(&key);
        }
        let now = factory.plant.now_ms();
        let mut set = self.runs.write().unwrap_or_else(|e| e.into_inner());
        let old: BTreeMap<(BlockPos, u8), (bool, u8, bool, u64)> = set
            .0
            .drain(..)
            .map(|r| {
                let next = r.meter.map_or(r.cover.next_ms(), |m| m.2);
                (r.key, (r.pull, r.cover.tier, r.meter.is_some(), next))
            })
            .collect();
        for (&(pos, face), cfg) in &self.cfg {
            let other = pos.offset(STEP[usize::from(face)]);
            let Some(host) = open(
                factory,
                chests,
                world,
                pos,
                other,
                (!cfg.pull).then_some(self.item_count),
            ) else {
                continue;
            };
            let Some(far) = open(
                factory,
                chests,
                world,
                other,
                pos,
                cfg.pull.then_some(self.item_count),
            ) else {
                continue;
            };
            let dir = if cfg.pull {
                Direction::Pull
            } else {
                Direction::Push
            };
            let mut cover = PushCover::new(cfg.tier, dir);
            cover.whitelist = cfg.keys.clone();
            let step = if cfg.meter.is_some() {
                METER_INTERVAL_MS
            } else {
                TICK_MS
            };
            let next = match old.get(&(pos, face)) {
                Some(&(pull, tier, meter, next))
                    if pull == cfg.pull && tier == cfg.tier && meter == cfg.meter.is_some() =>
                {
                    next
                }
                _ => (now / step + 1) * step,
            };
            set.0.push(Run {
                key: (pos, face),
                pull: cfg.pull,
                cover: cover.resume_at(next),
                meter: cfg.meter.map(|(item, mode)| (item, mode, next)),
                host,
                other: far,
            });
        }
    }
}

fn is_end<C: ChestAccess>(factory: &Factory, chests: &C, world: &World, pos: BlockPos) -> bool {
    factory.machines.machine_at(pos).is_some() || chests.is_chest_block(world, pos)
}

/// 一格的存储句柄：`source` 是取货端时给出物品表大小，机器据此取货；箱子取底座句柄。
fn open<C: ChestAccess>(
    factory: &Factory,
    chests: &mut C,
    world: &World,
    pos: BlockPos,
    device: BlockPos,
    source: Option<u32>,
) -> Option<Shared<dyn ItemStore>> {
    if let Some(id) = factory.machines.machine_at(pos) {
        return factory.machine_face_range(id, source.unwrap_or(0));
    }
    super::endpoint::open(chests, world, pos, device).map(|(_, store)| store)
}
