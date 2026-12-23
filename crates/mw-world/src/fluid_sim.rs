//! 流体模拟：按游戏刻推进的“拉取”式元胞更新。
//!
//! 每个到期的格子只根据邻居的当前状态计算自己的下一状态，所有到期格子先算完再一起写入，
//! 所以结果与格子的处理顺序无关，同样的输入在各平台上得到同样的世界。
//! 规则：
//! - 上方是同类流体，这一格是满流（`max_flow`）。
//! - 水平邻居是源，贡献 `max_flow`；是流动，贡献自身液位减一。邻居下方还能往下流时，它先往下流，不再水平扩散。
//!   下方也是同类源的源不算“还能往下流”，水体的侧面破开后整面都会流出来。
//! - 取各项最大值；没有任何支撑的流动格子退回空气，所以失去源之后水面逐层退去。
//! - 源不会自己消失。`infinite` 的流体在两个相邻源之间、下方稳固的空位生成新源。
//! - 两类流体相遇按登记的接触规则替换。

use std::collections::{BTreeSet, HashSet};

use crate::block::{BlockId, BlockRegistry};
use crate::coords::{BlockPos, ChunkPos};
use crate::fluid::replaceable;
use crate::fluid_def::FluidInfo;
use crate::world::{BlockAccess, World, WorldEvent};

const HORIZONTAL: [[i32; 3]; 4] = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]];
const ALL6: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// 待更新的格子表。可存进存档：内容只是（到期刻，位置）。
#[derive(Clone, Debug, Default)]
pub struct FluidSim {
    due: BTreeSet<(u64, BlockPos)>,
}

impl FluidSim {
    /// 创建空的待更新表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 还有几格等待更新，含尚未到期的。
    pub fn pending(&self) -> usize {
        self.due.len()
    }

    /// 方块变化后调用：本格和六个邻格需要重新计算。
    /// 头顶是源时，源四周的格子也要重算：它能不能向旁边流取决于脚下这一格。
    /// 仅当某格及其 6 邻都不含流体时跳过入队，与现有流动语义等价。
    pub fn notify(&mut self, world: &World, registry: &dyn BlockRegistry, pos: BlockPos, now: u64) {
        let above = pos.offset([0, 1, 0]);
        let perched = world
            .block(above)
            .and_then(|id| registry.fluid(id))
            .is_some_and(|f| f.is_source());
        let beside = HORIZONTAL.iter().filter(|_| perched);
        let beside = beside.map(|&d| above.offset(d));
        let around = ALL6.iter().map(|&d| pos.offset(d)).chain(beside);
        for p in std::iter::once(pos).chain(around) {
            if world.block(p).is_some() {
                if let Some(delay) = self.interval_at(world, registry, p) {
                    self.due.insert((now + delay, p));
                }
            }
        }
    }

    /// 把世界事件里的方块变化转成待更新格子，并批量清理已卸载区块的待更新项（不通知邻区块）。
    pub fn process_events(
        &mut self,
        world: &World,
        registry: &dyn BlockRegistry,
        events: &[WorldEvent],
        now: u64,
    ) {
        let mut unloaded: HashSet<ChunkPos> = HashSet::new();
        for e in events {
            match *e {
                WorldEvent::BlockChanged { pos, .. } => self.notify(world, registry, pos, now),
                WorldEvent::ChunkUnloaded(cp) => {
                    unloaded.insert(cp);
                }
                WorldEvent::ChunkLoaded(_) => {}
            }
        }
        if !unloaded.is_empty() {
            self.due.retain(|(_, p)| {
                let cp = p.chunk();
                !unloaded.contains(&cp) || world.is_loaded(cp)
            });
        }
    }

    /// 新载入区块里真正会变化的格子排入待更新：流体格本身，和紧邻它的可替换空位。
    /// 静止的水体（海面、湖面）不排入，只有被扰动的格才会计算。
    pub fn notify_chunk(
        &mut self,
        world: &World,
        registry: &dyn BlockRegistry,
        chunk: ChunkPos,
        now: u64,
    ) {
        let Some(c) = world.chunk(chunk) else { return };
        if c.is_empty() {
            return;
        }
        let origin = chunk.origin();
        for (lp, id) in c.iter() {
            let Some(info) = registry.fluid(id) else {
                continue;
            };
            let pos = origin.offset([lp.x as i32, lp.y as i32, lp.z as i32]);
            let delay = registry
                .fluid_kind(info.kind)
                .map_or(1, |k| k.tick_interval) as u64;
            if next_state(world, registry, pos).is_some() {
                self.due.insert((now + delay, pos));
            }
            for d in ALL6 {
                let n = pos.offset(d);
                let open = world.block(n).is_some_and(|b| replaceable(registry, b));
                if open && next_state(world, registry, n).is_some() {
                    self.due.insert((now + delay, n));
                }
            }
        }
    }

    fn interval_at(
        &self,
        world: &World,
        registry: &dyn BlockRegistry,
        pos: BlockPos,
    ) -> Option<u64> {
        std::iter::once(pos)
            .chain(ALL6.iter().map(|&d| pos.offset(d)))
            .filter_map(|p| {
                world
                    .block(p)
                    .and_then(|id| registry.fluid(id))
                    .and_then(|f| registry.fluid_kind(f.kind))
            })
            .map(|k| k.tick_interval as u64)
            .min()
    }

    /// 推进到游戏刻 `now`，最多更新 `budget` 个格子（超出的留到下次）。返回实际改变的格子数。
    pub fn step(
        &mut self,
        world: &mut World,
        registry: &dyn BlockRegistry,
        now: u64,
        budget: usize,
    ) -> usize {
        let mut batch: BTreeSet<BlockPos> = BTreeSet::new();
        while batch.len() < budget {
            match self.due.first() {
                Some(&(t, p)) if t <= now => {
                    self.due.pop_first();
                    if world.is_loaded(p.chunk()) {
                        batch.insert(p);
                    }
                }
                _ => break,
            }
        }
        let updates: Vec<(BlockPos, BlockId)> = batch
            .iter()
            .filter_map(|&p| next_state(world, registry, p).map(|b| (p, b)))
            .collect();
        let mut changed = 0;
        for &(p, b) in &updates {
            if world.set_block_with(p, b, registry).is_some() {
                changed += 1;
            }
        }
        for &(p, _) in &updates {
            self.notify(world, registry, p, now);
        }
        changed
    }
}

/// 格子 `pos` 的下一状态。不变时返回 `None`。
fn next_state(world: &World, registry: &dyn BlockRegistry, pos: BlockPos) -> Option<BlockId> {
    let cur = world.block(pos)?;
    let cur_fluid = registry.fluid(cur);
    if cur_fluid.is_none() && !replaceable(registry, cur) {
        return None;
    }
    let at = |d: [i32; 3]| world.block(pos.offset(d));
    // 接触反应只作用于已有的流体。
    if let Some(info) = cur_fluid {
        if let Some(def) = registry.fluid_kind(info.kind) {
            for c in &def.contacts {
                let touched = ALL6
                    .iter()
                    .filter_map(|&d| at(d))
                    .filter_map(|id| registry.fluid(id))
                    .any(|f| f.kind == c.other);
                if touched {
                    let to = if info.is_source() {
                        c.on_source
                    } else {
                        c.on_flow
                    };
                    return (to != cur).then_some(to);
                }
            }
        }
        if info.is_source() {
            return None;
        }
    }
    let mut best: Option<FluidInfo> = None;
    let mut consider = |kind: u8, level: u8| {
        if level > 0 && best.is_none_or(|b| level > b.level || (level == b.level && kind < b.kind))
        {
            best = Some(FluidInfo { kind, level });
        }
    };
    if let Some(f) = at([0, 1, 0]).and_then(|id| registry.fluid(id)) {
        let max = registry.fluid_kind(f.kind).map_or(0, |k| k.max_flow);
        consider(f.kind, max);
    }
    for d in HORIZONTAL {
        let Some(f) = at(d).and_then(|id| registry.fluid(id)) else {
            continue;
        };
        let n = pos.offset(d);
        // 邻居下方还能往下流时，它不再水平扩散；源压在同类源上是静止水体，照样向旁边流。
        let below = world.block(n.offset([0, -1, 0])).unwrap_or(BlockId(0));
        let column = registry.fluid(below).filter(|b| b.kind == f.kind);
        let falls = replaceable(registry, below)
            || column.is_some_and(|b| !(f.is_source() && b.is_source()));
        if falls {
            continue;
        }
        let max = registry.fluid_kind(f.kind).map_or(0, |k| k.max_flow);
        consider(f.kind, if f.is_source() { max } else { f.level - 1 });
    }
    // 取之不尽：两个相邻的源夹住、下方稳固的格子成为源。
    if let Some(b) = best {
        let infinite = registry.fluid_kind(b.kind).is_some_and(|k| k.infinite);
        if infinite {
            let sources = HORIZONTAL
                .iter()
                .filter_map(|&d| at(d).and_then(|id| registry.fluid(id)))
                .filter(|f| f.kind == b.kind && f.is_source())
                .count();
            let below = world.block(pos.offset([0, -1, 0])).unwrap_or(BlockId(0));
            let firm = registry.is_solid(below)
                || registry
                    .fluid(below)
                    .is_some_and(|f| f.kind == b.kind && f.is_source());
            if sources >= 2 && firm {
                best = Some(FluidInfo {
                    kind: b.kind,
                    level: FluidInfo::SOURCE,
                });
            }
        }
    }
    let target = match best {
        Some(b) => registry.fluid_block(b.kind, b.level)?,
        None => BlockId(0),
    };
    // 非流体、非空气的可替换方块（植物）没有流体支撑时保持原样。
    if best.is_none() && cur_fluid.is_none() {
        return None;
    }
    (target != cur).then_some(target)
}
