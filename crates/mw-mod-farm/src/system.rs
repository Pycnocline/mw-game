//! 安排田地、杂交、再生和温室的下一次到期事件。
use crate::{
    field::{Bed, CropView},
    FARM_ID,
};
use mw_crops::{CropTable, GhEvent, GhStock, Greenhouse, PlotState, RegenSpot};
use mw_genome::{Capacity, Climate};
use mw_runtime::{Context, System, Wake};
use std::{collections::BTreeMap, sync::Arc};

/// 自动收获入仓的摘要，不是物品本身。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Harvest {
    /// 温室槽号。
    pub slot: usize,
    /// 实际入库件数。
    pub count: u32,
}
/// 种植状态、收获仓和野生点。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FarmSnapshot {
    /// 露天农田。
    pub plots: BTreeMap<u8, CropView>,
    /// 待杂交的双杆架与下次检查时刻。
    pub sticks: BTreeMap<u8, u64>,
    /// 各槽的作物标识与下次成长时刻，缺料或气候阻塞时为 None。
    pub slots: BTreeMap<usize, (String, Option<u64>)>,
    /// 温室功率。
    pub power_w: u32,
    /// 温室剩余物资。
    pub stock: GhStock,
    /// 果丛和纤维草的可摘时刻。
    pub ready_at: [u64; 2],
    /// 已收获、尚未取走的物品。
    pub outputs: BTreeMap<String, u64>,
    /// 基础气候。
    pub climate: Climate,
    /// 田地是否有水。
    pub watered: bool,
}
/// 田地和温室共享一个收获仓；杂交使用世界种子和格号。
#[derive(Clone)]
pub struct FarmSystem {
    pub(super) seed: u64,
    pub(super) now: u64,
    pub(super) crops: Arc<CropTable>,
    pub(super) plots: BTreeMap<u8, Bed>,
    pub(super) sticks: BTreeMap<u8, u64>,
    pub(super) climate: Climate,
    pub(super) watered: bool,
    pub(super) house: Greenhouse,
    pub(super) stock: GhStock,
    pub(super) slots: BTreeMap<usize, (u16, Option<u64>)>,
    pub(super) spots: [RegenSpot; 2],
    pub(super) outputs: BTreeMap<String, u64>,
}
impl FarmSystem {
    fn next(&self) -> Wake {
        let plots = self.plots.values().filter_map(|p| match p.plot.state() {
            PlotState::Growing { due_ms, .. } => Some(due_ms),
            _ => None,
        });
        plots
            .chain(self.sticks.values().copied())
            .chain(self.slots.values().filter_map(|v| v.1))
            .chain(self.spots.iter().map(|s| s.remaining_ms(0)))
            .filter(|t| *t > self.now)
            .min()
            .map_or(Wake::Idle, Wake::At)
    }
    pub(super) fn produce(&mut self, crop: u16, n: u32) {
        if n > 0 {
            let id = self.crops.defs[crop as usize].produce.clone();
            *self.outputs.entry(id).or_default() += u64::from(n);
        }
    }
    pub(super) fn settle(&mut self, now: u64) -> Vec<Harvest> {
        self.now = now;
        self.grow(now);
        self.cross(now);
        self.grow(now);
        let events = self.house.advance_to(
            now,
            self.climate,
            &mut self.stock,
            &self.crops,
            100,
            &Capacity(u32::MAX),
        );
        self.slots = self.inspect().expect("合法温室的规则库记录");
        let mut notices = vec![];
        for ev in events {
            if let GhEvent::Harvest { slot, items, .. } = ev {
                self.produce(self.slots[&slot].0, items);
                notices.push(Harvest { slot, count: items });
            }
        }
        notices
    }
}
impl System for FarmSystem {
    type Snapshot = FarmSnapshot;
    fn name(&self) -> &'static str {
        FARM_ID
    }
    fn first_wake(&self) -> Wake {
        Wake::Idle
    }
    fn wake_after_command(&self, _: u64) -> Option<Wake> {
        Some(self.next())
    }
    fn writes(&self) -> &[&'static str] {
        &["base:farm_plots", "base:farm_harvest"]
    }
    fn command(&mut self, now: u64, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let text = std::str::from_utf8(bytes).map_err(|_| "农田命令不是 UTF-8")?;
        if now < self.now {
            return Err("农田时钟倒退".into());
        }
        let mut draft = self.clone();
        draft.now = now;
        draft.apply(&text.split_ascii_whitespace().collect::<Vec<_>>())?;
        draft.settle(now);
        *self = draft;
        Ok(vec![])
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        for event in self.settle(ctx.now_ms()) {
            ctx.emit(event);
        }
        ctx.changed();
        self.next()
    }
    fn snapshot(&self) -> FarmSnapshot {
        let key = |c: u16| format!("base:crop_{}", self.crops.defs[c as usize].id);
        FarmSnapshot {
            climate: self.climate,
            watered: self.watered,
            plots: self
                .plots
                .iter()
                .map(|(&i, p)| {
                    (
                        i,
                        CropView {
                            id: key(p.crop),
                            traits: p.traits,
                            nutrient: p.soil.nutrient,
                            state: p.plot.state(),
                        },
                    )
                })
                .collect(),
            sticks: self.sticks.clone(),
            slots: self
                .slots
                .iter()
                .map(|(&i, &(c, due))| (i, (key(c), due)))
                .collect(),
            power_w: self.house.power_w(),
            stock: self.stock.clone(),
            ready_at: self.spots.map(|s| s.remaining_ms(0)),
            outputs: self.outputs.clone(),
        }
    }
    fn save(&self) -> Vec<u8> {
        self.encode()
    }
    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err("未知农田版本".into());
        }
        self.decode(bytes)
    }
}
