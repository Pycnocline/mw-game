//! 物流运行时系统：推进物品管线、流体管线并维护箱罐及管道标签。

use crate::codec::{decode_system, encode_system};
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
    pub(super) changes: Changes,
}

impl LogisticsSystem {
    /// 构造空物流系统，便于测试独立恢复校验。
    pub fn empty() -> Self {
        Self::default()
    }

    // 命令只能追加线路和注液，拆除、读档时重建。避免每次发命令都遍历空管。
    pub(super) fn rebuild_fluid_index(&mut self) {
        self.fluid_sources = self.fluid_links.iter().map(|e| e.src_pos).collect();
        self.fluid_running = self.has_fluid_work();
    }

    fn has_fluid_work(&self) -> bool {
        self.fluid_links.iter().any(|e| {
            e.link.line.in_transit() > 0
                || e.link
                    .src
                    .read()
                    .unwrap_or_else(|e| e.into_inner())
                    .amount()
                    > 0
        })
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
            if before.0 != src.amount() {
                self.changes.tanks.insert(e.src_pos);
            }
            if before.1 != dst.amount() {
                self.changes.tanks.insert(e.dst_pos);
            }
            moved |= before != (src.amount(), dst.amount(), position(e.link.line.volumes()));
        }
        if moved {
            self.fluid_running = self.has_fluid_work();
            self.changes.fluid_moved = true;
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
