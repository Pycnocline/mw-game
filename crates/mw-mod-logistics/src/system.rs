//! 物流运行时系统：推进物品管线、流体管线并维护箱罐及管道标签。

use crate::codec::{decode_system, encode_system};
use crate::types::{ChestDiag, LogisticsSnapshot, TankDiag};
use crate::{FreightChanged, LOGISTICS_ID};
use mw_logistics::client::{FluidLink, ItemLink, Shared};
use mw_logistics::fluid::TICK_MS;
use mw_logistics::store::{Chest, Tank};
use mw_logistics::tag::TagMap;
use mw_logistics::tag_look::TagLooks;
use mw_runtime::{Context, Stage, System, Wake};
use mw_world::BlockPos;
use std::collections::BTreeMap;

pub(crate) struct ChestEntry {
    pub stack_limit: u32,
    pub store: Shared<Chest>,
}

pub(crate) struct TankEntry {
    pub store: Shared<Tank>,
}

pub(crate) struct ItemLinkEntry {
    pub src_pos: BlockPos,
    pub dst_pos: BlockPos,
    pub fast: bool,
    pub segs: usize,
    pub link: ItemLink,
}

pub(crate) struct FluidLinkEntry {
    pub src_pos: BlockPos,
    pub dst_pos: BlockPos,
    pub tier: u32,
    pub segs: usize,
    pub link: FluidLink,
}

/// 在底座上运行物品传送线、流体管网、箱罐与管道标签表的系统。
#[derive(Default)]
pub struct LogisticsSystem {
    pub(crate) now_ms: u64,
    pub(crate) chests: BTreeMap<BlockPos, ChestEntry>,
    pub(crate) tanks: BTreeMap<BlockPos, TankEntry>,
    pub(crate) item_links: Vec<ItemLinkEntry>,
    pub(crate) fluid_links: Vec<FluidLinkEntry>,
    pub(crate) tags: TagMap,
    pub(crate) looks: TagLooks,
}

impl LogisticsSystem {
    /// 构造空物流系统，便于测试独立恢复校验。
    pub fn empty() -> Self {
        Self::default()
    }

    fn wake(&self, now: u64, fluid_active: bool) -> Wake {
        let item = self
            .item_links
            .iter()
            .filter_map(|e| e.link.line.next_event_ms())
            .min();
        let fluid = if fluid_active
            && self.fluid_links.iter().any(|e| {
                e.link.line.in_transit() > 0
                    || e.link
                        .src
                        .read()
                        .unwrap_or_else(|e| e.into_inner())
                        .amount()
                        > 0
            }) {
            now.checked_add(TICK_MS - now % TICK_MS)
        } else {
            None
        };
        item.into_iter()
            .chain(fluid)
            .min()
            .map_or(Wake::Idle, Wake::At)
    }

    fn fluid_tick(&mut self) -> bool {
        let position = |v: &[u32]| {
            v.iter()
                .enumerate()
                .map(|(i, &n)| i as u64 * u64::from(n))
                .sum::<u64>()
        };
        let mut moved = false;
        for e in &mut self.fluid_links {
            let mut src = e.link.src.write().unwrap_or_else(|e| e.into_inner());
            let mut dst = e.link.dst.write().unwrap_or_else(|e| e.into_inner());
            // 内部只向下游移动，即使端点没变也能从位置加权和识别移动。
            let before = (src.amount(), dst.amount(), position(e.link.line.volumes()));
            e.link.line.advance(TICK_MS, &mut src, &mut dst);
            moved |= before != (src.amount(), dst.amount(), position(e.link.line.volumes()));
        }
        moved
    }
}

impl System for LogisticsSystem {
    type Snapshot = LogisticsSnapshot;

    fn name(&self) -> &'static str {
        LOGISTICS_ID
    }

    fn stage(&self) -> Stage {
        Stage::Sim
    }

    fn first_wake(&self) -> Wake {
        Wake::Idle
    }

    fn writes(&self) -> &[&'static str] {
        &["base:transport_cells"]
    }

    fn wake_after_command(&self, now: u64) -> Option<Wake> {
        Some(self.wake(now, true))
    }

    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let now = ctx.now_ms();
        let item_due = self
            .item_links
            .iter()
            .any(|e| e.link.line.next_event_ms().is_some_and(|t| t <= now));
        if item_due {
            self.settle_items(now);
        }
        let fluid_due = now % TICK_MS == 0;
        let fluid_moved = fluid_due && self.fluid_tick();
        if item_due || fluid_moved {
            self.now_ms = now;
            ctx.changed();
            ctx.emit(FreightChanged { at_ms: now });
        }
        self.wake(now, !fluid_due || fluid_moved)
    }

    fn command(&mut self, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let output = self.exec_cmd(now_ms, payload)?;
        self.settle_items(now_ms);
        self.now_ms = now_ms;
        Ok(output)
    }

    fn snapshot(&self) -> LogisticsSnapshot {
        let mut items_stored = 0u64;
        let chests: Vec<ChestDiag> = self
            .chests
            .iter()
            .map(|(&pos, entry)| {
                let c = entry.store.read().unwrap_or_else(|e| e.into_inner());
                let total = c.total();
                items_stored += u64::from(total);
                ChestDiag {
                    pos,
                    slots: c.slots().len(),
                    contents: c
                        .slots()
                        .iter()
                        .map(|s| {
                            s.map(|v| crate::ItemCount {
                                item: v.item,
                                count: v.count,
                            })
                        })
                        .collect(),
                    limit: entry.stack_limit,
                    total,
                }
            })
            .collect();
        let mut fluid_stored_ml = 0u64;
        let tanks: Vec<TankDiag> = self
            .tanks
            .iter()
            .map(|(&pos, entry)| {
                let t = entry.store.read().unwrap_or_else(|e| e.into_inner());
                let contents = t.contents();
                fluid_stored_ml += u64::from(t.amount());
                TankDiag {
                    pos,
                    capacity: t.capacity(),
                    contents,
                }
            })
            .collect();
        let items_in_transit: u64 = self
            .item_links
            .iter()
            .map(|e| u64::from(e.link.line.in_transit()))
            .sum();
        let fluid_in_transit_ml: u64 = self
            .fluid_links
            .iter()
            .map(|e| u64::from(e.link.line.in_transit()))
            .sum();
        LogisticsSnapshot {
            now_ms: self.now_ms,
            chest_count: chests.len(),
            tank_count: tanks.len(),
            item_link_count: self.item_links.len(),
            lines: self
                .item_links
                .iter()
                .map(|line| {
                    use mw_logistics::belt::Segment;
                    let spec = if line.fast {
                        Segment::FAST
                    } else {
                        Segment::NORMAL
                    };
                    crate::LineView {
                        from: line.src_pos,
                        to: line.dst_pos,
                        ms: spec.service_ms * line.segs as u32,
                        room: if line.link.line.entry_free() {
                            spec.packet
                        } else {
                            0
                        },
                        whitelist: line.link.line.whitelist.clone(),
                    }
                })
                .collect(),
            fluid_link_count: self.fluid_links.len(),
            items_stored,
            items_in_transit,
            fluid_stored_ml,
            fluid_in_transit_ml,
            tag_count: self.tags.entries().count(),
            chests,
            tanks,
        }
    }

    fn save(&self) -> Vec<u8> {
        encode_system(self)
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err(format!("不支持的物流系统版本 {version}"));
        }
        decode_system(bytes)
    }
}
