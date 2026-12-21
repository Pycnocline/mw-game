//! 报警灯与蜂鸣器：六个邻格里有信号就换成发光的 `_lit` 方块，没有信号换回本名。
//!
//! 只记位置，读档后随区块流入重新认出，所以没有存档。

use crate::Industry;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent};
use std::collections::BTreeSet;

const KINDS: [&str; 2] = ["base:alarm_lamp", "base:alarm_horn"];

/// 世界里的报警器。
#[derive(Default)]
pub struct Alarms {
    /// 每种的（平时，报警）两个方块。
    pairs: Vec<(BlockId, BlockId)>,
    at: BTreeSet<BlockPos>,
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
                        self.at.insert(pos);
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
                            self.at.insert(origin.offset([x, y, z]));
                        }
                    }
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
    }

    /// 外观与信号不一致的格子和该换成的方块。
    pub(crate) fn edits(&self, world: &World, industry: &Industry) -> Vec<(BlockPos, BlockId)> {
        self.at
            .iter()
            .filter_map(|&pos| {
                let now = world.block(pos)?;
                let &(off, lit) = self.pairs.iter().find(|p| now == p.0 || now == p.1)?;
                let want = if industry.signal_around(pos) > 0 {
                    lit
                } else {
                    off
                };
                (now != want).then_some((pos, want))
            })
            .collect()
    }
}
