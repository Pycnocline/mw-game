//! 机房算力搬运：机房控制器按批产出“算力单元”，每次推进后从输出里取走，交给研究系统。
//!
//! 算力按完成批次计数，不按步长折算，所以推进频率不影响研究进度。单机与服务端的驱动入口都调用这里。

use std::collections::BTreeSet;

use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent, CHUNK_SIZE};

use crate::FactoryState;

/// 研究系统的目标名（`mw_mod_research::RESEARCH_ID`）。
const RESEARCH: &str = "base:research";
/// 算力记号的物品键。
const UNIT: &str = "compute_unit";

/// 已放置的机房控制器位置。不存档：读档后随方块事件重建。
pub(crate) struct ComputeRooms {
    blocks: BTreeSet<BlockId>,
    at: BTreeSet<BlockPos>,
}

impl ComputeRooms {
    pub(crate) fn new(registry: &dyn BlockRegistry) -> Self {
        let blocks = (2..=5)
            .filter_map(|g| registry.lookup(&format!("base:server_room_controller_t{g}")))
            .collect();
        Self {
            blocks,
            at: BTreeSet::new(),
        }
    }

    pub(crate) fn apply(&mut self, world: &World, events: &[WorldEvent]) {
        if self.blocks.is_empty() {
            return;
        }
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => {
                    if self.blocks.contains(&new) {
                        self.at.insert(pos);
                    } else {
                        self.at.remove(&pos);
                    }
                }
                WorldEvent::ChunkLoaded(c) => {
                    for x in 0..CHUNK_SIZE {
                        for y in 0..CHUNK_SIZE {
                            for z in 0..CHUNK_SIZE {
                                let p = c.origin().offset([x, y, z]);
                                if world.block(p).is_some_and(|b| self.blocks.contains(&b)) {
                                    self.at.insert(p);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

impl FactoryState {
    /// 取走机房输出里的算力单元并投给研究系统。没装研究系统时直接作废。
    pub(crate) fn drain_compute(&mut self) {
        let Some(item) = self.industry.items().id(UNIT).map(|i| i.0) else {
            return;
        };
        let industry = &mut self.industry;
        let points: u64 = self
            .compute
            .at
            .iter()
            .filter_map(|&pos| {
                industry.with_machine(pos, |m| {
                    let n = m.output.count(item);
                    u64::from(m.output.extract(item, n))
                })
            })
            .sum();
        if points == 0 {
            return;
        }
        if let Some(sites) = &mut self.sites {
            if let Err(e) = sites.system_command(RESEARCH, 1, &format!("compute_feed {points}")) {
                eprintln!("算力投入失败：{e}");
            }
        }
    }
}
