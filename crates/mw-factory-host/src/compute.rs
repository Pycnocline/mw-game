//! 工业研究的搬运：研究台里的样品拿去开题，机房控制器产出的“算力单元”取走投给研究系统。
//!
//! 算力按完成批次计数，不按步长折算，所以推进频率不影响研究进度。单机与服务端的驱动入口都调用这里。

use std::collections::BTreeSet;

use mw_mod_research::{ResearchSnapshot, RESEARCH_ID};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent, CHUNK_SIZE};

use crate::FactoryState;

/// 算力记号的物品键。
const UNIT: &str = "compute_unit";

/// 研究台档位，开题前报给研究系统。
const BENCH_TIER: u8 = 3;

/// 按方块编号记下的一类机器位置。
#[derive(Default)]
struct Placed {
    blocks: BTreeSet<BlockId>,
    at: BTreeSet<BlockPos>,
}

/// 已放置的机房控制器与研究台位置。不存档：读档后随方块事件重建。
pub(crate) struct ComputeRooms {
    rooms: Placed,
    benches: Placed,
}

impl Placed {
    fn apply(&mut self, world: &World, events: &[WorldEvent]) {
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
                WorldEvent::ChunkLoaded(c)
                    if mw_world::chunk_may_have(world, c, |b| self.blocks.contains(&b)) =>
                {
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

impl ComputeRooms {
    pub(crate) fn new(registry: &dyn BlockRegistry) -> Self {
        let placed = |names: Vec<String>| Placed {
            blocks: names.iter().filter_map(|n| registry.lookup(n)).collect(),
            at: BTreeSet::new(),
        };
        Self {
            rooms: placed(
                (2..=5)
                    .map(|g| format!("base:server_room_controller_t{g}"))
                    .collect(),
            ),
            benches: placed(vec!["base:research_bench_t3".into()]),
        }
    }

    pub(crate) fn apply(&mut self, world: &World, events: &[WorldEvent]) {
        self.rooms.apply(world, events);
        self.benches.apply(world, events);
    }
}

impl FactoryState {
    /// 研究台里有能开题的样品就取一件开题。用不上的样品原样留着，玩家可以取回。
    fn drain_samples(&mut self) {
        if self.compute.benches.at.is_empty() {
            return;
        }
        let Some(sites) = &mut self.sites else {
            return;
        };
        for &pos in &self.compute.benches.at {
            let Some(wanted) = sites
                .snapshot::<ResearchSnapshot>()
                .map(|s| s.wanted.clone())
            else {
                return;
            };
            for w in wanted {
                let Some(item) = self.industry.items().id(&w.sample).map(|i| i.0) else {
                    continue;
                };
                let taken = self
                    .industry
                    .with_machine(pos, |m| m.input.extract(item, 1));
                if taken != Some(1) {
                    continue;
                }
                let commands = [
                    format!("tier_set {BENCH_TIER}"),
                    format!("material_add {} 1", w.sample),
                    format!("enqueue {} {}", w.bench, w.research),
                ];
                for text in commands {
                    if let Err(e) = sites.system_command(RESEARCH_ID, 1, &text) {
                        eprintln!("研究开题失败：{e}");
                        break;
                    }
                }
                break;
            }
        }
    }

    /// 研究台样品开题，再把机房输出里的算力单元投给研究系统。没装研究系统时算力直接作废。
    pub(crate) fn drain_compute(&mut self) {
        self.drain_samples();
        let Some(item) = self.industry.items().id(UNIT).map(|i| i.0) else {
            return;
        };
        let industry = &mut self.industry;
        let points: u64 = self
            .compute
            .rooms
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
            if let Err(e) = sites.system_command(RESEARCH_ID, 1, &format!("compute_feed {points}"))
            {
                eprintln!("算力投入失败：{e}");
            }
        }
    }
}
