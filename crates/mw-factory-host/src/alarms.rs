//! 报警灯与蜂鸣器：六个邻格里有信号就换成发光的 `_lit` 方块，没有信号换回本名。
//!
//! 只记位置，读档后随区块流入重新认出，所以没有存档。
//! 只查新放下、外观被改过、或邻格信号强度变了的报警器，平时不扫描。

use crate::Industry;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent};
use std::collections::BTreeSet;

const STEP: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

const KINDS: [&str; 2] = ["base:alarm_lamp", "base:alarm_horn"];

/// 世界里的报警器。
#[derive(Default)]
pub struct Alarms {
    /// 每种的（平时，报警）两个方块。
    pairs: Vec<(BlockId, BlockId)>,
    at: BTreeSet<BlockPos>,
    /// 外观可能与信号不一致、下次要查的报警器。可重复，查之前排序去重；容量留着反复用。
    stale: Vec<BlockPos>,
}

impl Alarms {
    /// 按注册表认出两种报警器；缺发光变体的不收。
    pub fn new(registry: &dyn BlockRegistry) -> Self {
        let pairs = KINDS
            .iter()
            .filter_map(|name| {
                let lit = format!("{name}{}", mw_world::glow::LIT_SUFFIX);
                Some((registry.lookup(name)?, registry.lookup(&lit)?))
            })
            .collect();
        Self {
            pairs,
            at: BTreeSet::new(),
            stale: Vec::new(),
        }
    }

    fn is_alarm(&self, id: BlockId) -> bool {
        self.pairs.iter().any(|&(a, b)| id == a || id == b)
    }

    /// 跟着世界事件记下报警器的位置。
    pub fn apply(&mut self, world: &World, events: &[WorldEvent]) {
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => {
                    if self.is_alarm(new) {
                        self.add(pos);
                    } else {
                        self.at.remove(&pos);
                    }
                }
                WorldEvent::ChunkLoaded(c) => {
                    let Some(chunk) = world.chunk(c) else {
                        continue;
                    };
                    if !chunk.palette().iter().any(|&b| self.is_alarm(b)) {
                        continue;
                    }
                    let origin = c.origin();
                    for (local, block) in chunk.iter() {
                        if self.is_alarm(block) {
                            let [x, y, z] = [local.x, local.y, local.z].map(i32::from);
                            self.add(origin.offset([x, y, z]));
                        }
                    }
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
    }

    fn add(&mut self, pos: BlockPos) {
        self.at.insert(pos);
        self.stale.push(pos);
    }

    /// 全部重查一遍。
    pub(crate) fn recheck_all(&mut self) {
        self.stale.clear();
        self.stale.extend(&self.at);
    }

    /// 这些格子的信号强度变了，挨着的报警器要重查。
    pub(crate) fn signals_changed(&mut self, cells: &[([i32; 3], u8, u8)]) {
        for &([x, y, z], _, _) in cells {
            let pos = BlockPos::new(x, y, z);
            for face in STEP {
                let near = pos.offset(face);
                if self.at.contains(&near) {
                    self.stale.push(near);
                }
            }
        }
    }

    /// 外观与信号不一致的格子和该换成的方块。给出过改动的格子下次还查，直到外观对上。
    pub(crate) fn edits(&mut self, world: &World, industry: &Industry) -> Vec<(BlockPos, BlockId)> {
        let pairs = &self.pairs;
        let mut out = Vec::new();
        self.stale.sort_unstable();
        self.stale.dedup();
        self.stale.retain(|&pos| {
            let Some(now) = world.block(pos) else {
                return false;
            };
            let Some(&(off, lit)) = pairs.iter().find(|p| now == p.0 || now == p.1) else {
                return false;
            };
            let want = if industry.signal_around(pos) > 0 {
                lit
            } else {
                off
            };
            if now != want {
                out.push((pos, want));
            }
            now != want
        });
        out
    }
}
