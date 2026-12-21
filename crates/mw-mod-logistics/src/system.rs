//! 物流运行时系统：推进物品管线、流体管线并维护箱罐及管道标签。

use crate::codec::{decode_system, encode_system};
use crate::flow::Flow;
use crate::snapshot::Changes;
use crate::transfer::Schedule;
use crate::types::LogisticsSnapshot;
use crate::{FreightChanged, LOGISTICS_ID};
use mw_logistics::client::{FluidLink, ItemLink, Shared};
use mw_logistics::fluid::TICK_MS;
use mw_logistics::store::{Chest, Tank};
use mw_logistics::tag::TagMap;
use mw_logistics::tag_look::TagLooks;
use mw_runtime::{Context, Stage, System, Wake};
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};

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
    pub(super) schedule: Schedule,
    pub(super) fluid_sources: BTreeSet<BlockPos>,
    pub(super) fluid_running: bool,
    pub(super) flow: Flow,
    pub(super) changes: Changes,
}

impl LogisticsSystem {
    /// 构造空物流系统，便于测试独立恢复校验。
    pub fn empty() -> Self {
        Self::default()
    }

    fn wake(&self, now: u64, fluid_active: bool) -> Wake {
        let item = self.next_item_ms();
        let fluid = if fluid_active && self.fluid_running {
            now.checked_add(TICK_MS - now % TICK_MS)
        } else {
            None
        };
        item.into_iter()
            .chain(fluid)
            .min()
            .map_or(Wake::Idle, Wake::At)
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
        let item_due = self.next_item_ms().is_some_and(|t| t <= now);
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
        self.full_snapshot()
    }

    fn refresh_snapshot(&mut self, previous: &mut LogisticsSnapshot) {
        self.publish(previous);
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
