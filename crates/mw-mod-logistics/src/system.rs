//! 物流运行时系统：推进物品管线、流体管线并维护箱罐及管道标签。

use crate::codec::{decode_system, encode_system};
use crate::types::{ChestDiag, LogisticsSnapshot, TankDiag};
use crate::LOGISTICS_ID;
use mw_logistics::client::{FluidLink, ItemLink, Shared};
use mw_logistics::store::{Chest, Tank};
use mw_logistics::tag::TagMap;
use mw_logistics::tag_look::TagLooks;
use mw_power::PowerClient;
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

    fn wake(&self) -> Wake {
        if self.item_links.is_empty() && self.fluid_links.is_empty() {
            Wake::Idle
        } else {
            Wake::EveryTick
        }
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

    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let before = self.snapshot();
        let now = ctx.now_ms();
        for entry in &mut self.item_links {
            entry.link.step(now, &[]);
        }
        for entry in &mut self.fluid_links {
            entry.link.step(now, &[]);
        }
        self.now_ms = now;
        if self.snapshot() != before {
            ctx.changed();
        }
        self.wake()
    }

    fn command(&mut self, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        self.exec_cmd(now_ms, payload)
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
