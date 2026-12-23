//! 服务端畜牧宿主：规则全在 `mw-mod-husbandry` 的共享 `host` 模块（与单机同一份），这里只做接线。
//!
//! - 状态：[`HusbandryServer`] 持有 [`HusbandryHost`]，独占 `husbandry_state` 域，与单机同名同字节。
//! - 交互：喂饲料、繁殖与取产出经现有 `Use` 命令的 [`plan::plan_use`] 钩子；
//!   拆饲槽与围栏经现有 `Break` 命令，破坏规格由 [`specs`] 补进方块规则表，提交后 [`plan::settle`] 通知宿主。
//! - 推进：模拟线程每刻调 [`step`]，把世界毫秒时钟交给宿主；生物的绑定与出生经生物宿主。
//! - 与单机不同：产出不掉在饲槽上方，留在畜栏里，点饲槽直接入包（背包放不下则整条操作被拒）；
//!   拆饲槽时畜栏里没取走的产出随之丢弃；开始繁殖与创造模式喂料没有背包变化，
//!   以“原地重写饲槽方块”作为世界写入，让回执与日志照常；
//!   宿主状态只在安全边界落盘，崩溃后按日志重放的只有方块与背包。

mod graze;
pub(in crate::authority) mod hunt;
pub(in crate::authority) mod plan;
mod specs;
mod step;
pub(in crate::authority) mod tend;
mod world;

use crate::authority::block_table::BlockTable;
use anyhow::{Context, Result};
use mw_items::ItemRegistry;
use mw_mod_husbandry::host::{
    HusbandryHost, FLEECE_ITEM, FODDER_ITEM, HUSBANDRY_DOMAIN, LEGACY_PENS_DOMAIN, TROUGH_BLOCK,
};
use mw_runtime::{PackPlan, StateStore};
use mw_world::ChunkPos;
use std::collections::BTreeSet;

pub(in crate::authority) use graze::Round;
pub(in crate::authority) use mw_mod_husbandry::host::{
    FODDER_ITEM as FODDER, PEN_FENCE_BLOCK as FENCE,
};

use specs::{apply_specs, HUSBANDRY_PACK};

/// 畜牧宿主与它需要的世界读数。
pub(in crate::authority) struct HusbandryServer {
    host: HusbandryHost,
    /// 交互核对通过后待提交的新状态，只在同一次命令内有效。
    pending: Option<HusbandryHost>,
    /// 饲槽在存档方块表里的编号。
    trough: u32,
    last_ms: u64,
    seen: BTreeSet<ChunkPos>,
    land: world::Land,
    /// 最近的惊吓，只在内存里。
    scares: Vec<mw_behavior::Scare>,
}

/// 计划里有畜牧且物品表认识畜牧物品时装配，并把方块破坏规格补进规则表。
/// 读不出的 `husbandry_state` 域拒绝开服。
pub(in crate::authority) fn open(
    plan: &PackPlan,
    store: &mut dyn StateStore,
    items: &ItemRegistry,
    block_names: &[String],
    table: &mut BlockTable,
    seed: i64,
    now: u64,
) -> Result<Option<HusbandryServer>> {
    if !plan.contains(HUSBANDRY_PACK) {
        return Ok(None);
    }
    let known = [
        FODDER_ITEM,
        "milk",
        "egg",
        "trough",
        "pen_fence",
        FLEECE_ITEM,
    ];
    if known.iter().any(|key| items.id(key).is_none()) {
        eprintln!("mw-network: 物品表缺少畜牧物品，畜牧玩法包本次不接线");
        return Ok(None);
    }
    let state = store.read_state(HUSBANDRY_DOMAIN)?;
    let legacy = match state {
        Some(_) => None,
        None => store.read_state(LEGACY_PENS_DOMAIN)?,
    };
    let mut host = HusbandryHost::new();
    host.load(state.as_deref(), legacy.as_deref())
        .map_err(|e| anyhow::anyhow!("{HUSBANDRY_DOMAIN}: {e}"))?;
    let trough = block_names
        .iter()
        .position(|n| n == TROUGH_BLOCK)
        .map(|i| i as u32)
        .with_context(|| format!("存档方块表缺少 {TROUGH_BLOCK}"))?;
    apply_specs(table);
    Ok(Some(HusbandryServer {
        host,
        pending: None,
        trough,
        last_ms: now,
        seen: BTreeSet::new(),
        scares: Vec::new(),
        land: world::Land {
            seed: seed as u64,
            grass: block_names
                .iter()
                .position(|n| n == "base:grass")
                .map(|i| i as u32),
        },
    }))
}

impl crate::authority::state::AuthorityState {
    /// `id` 是能上鞍的野生牲畜时返回它的位置：畜栏里的不算，只在主维度。
    pub(in crate::authority) fn saddle_target(&self, id: u64) -> Option<[i32; 3]> {
        let husbandry = self.husbandry.as_ref()?;
        if husbandry.host.penned(id) || !self.cur_dim.is_main() {
            return None;
        }
        self.wildlife
            .active_actors()
            .into_iter()
            .find(|(a, kind, _)| *a == id && kind == mw_transport::MOUNT_HOST_KIND)
            .map(|(_, _, pos_mm)| pos_mm)
    }
}

impl HusbandryServer {
    /// 写 `husbandry_state` 域，字节与单机相同。
    pub(in crate::authority) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        store.write_state(HUSBANDRY_DOMAIN, &self.host.save())?;
        Ok(())
    }
}
