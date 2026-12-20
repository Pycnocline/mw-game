//! 服务端农耕宿主：规则全在共享的 `mw-farm-host`（与单机同一份），这里只做接线。
//!
//! - 状态：[`FarmServer`] 持有 [`FarmHost`]，独占 `farm_plots` 域，与单机同名同字节。
//! - 交互：开垦、种植与收获经现有 `Use` 命令的 [`plan::plan_use`] 钩子；
//!   拆耕地与作物经现有 `Break` 命令，破坏规格由 [`specs`] 补进方块规则表，提交后 [`plan::settle`] 通知宿主。
//! - 推进：模拟线程每刻调 [`step`]，把世界毫秒时钟交给宿主，再把变化的作物阶段经地形 `place` 写回。
//! - 与单机不同：收获的小麦与种子直接入包（与服务端其他方块掉落一致），背包放不下则整条操作被拒；
//!   拆带作物的耕地时，上方作物被移除，但不再额外掉落一粒种子；
//!   宿主状态只在安全边界落盘，崩溃后日志重放的方块写入不含农田状态，
//!   下次种植或开垦时会补回缺失的耕地，作物方块则按普通方块处理。

mod grid;
pub(in crate::authority) mod plan;
mod specs;
mod step;

use crate::authority::block_table::BlockTable;
use anyhow::{Context, Result};
use mw_items::ItemRegistry;
use mw_mod_farm::host::{FarmHost, FARM_PLOTS_DOMAIN};
use mw_runtime::{PackPlan, StateStore};
use mw_world::environment::WeatherRegistry;
use mw_world::ChunkPos;
use mw_world::Registry;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use specs::{apply_specs, default_items, ensure_farm_blocks, FARM_PACK};

/// 农耕宿主与它需要的世界读数。
pub(in crate::authority) struct FarmServer {
    host: FarmHost,
    /// 交互核对通过后待提交的新状态，只在同一次命令内有效。
    pending: Option<FarmHost>,
    weather: WeatherRegistry,
    seed: i64,
    /// 按存档方块编号：是不是水。
    water: Vec<bool>,
    /// 耕地与阶段 1 到 4 的存档方块编号。
    ids: [u32; 5],
    last_ms: u64,
    seen: BTreeSet<ChunkPos>,
    revs: BTreeMap<[i32; 3], u64>,
    last_op: u64,
}

/// 玩家背包用的物品表：显式给定的优先；否则按计划追加农耕物品，没有农耕就是纯底座。
pub(in crate::authority) fn items(
    plan: &PackPlan,
    given: Option<Arc<ItemRegistry>>,
) -> Result<Arc<ItemRegistry>> {
    if let Some(items) = given {
        return Ok(items);
    }
    if let Some(items) = default_items(plan)? {
        return Ok(Arc::new(items));
    }
    let (items, _) = mw_sandbox::builtin().map_err(|e| anyhow::anyhow!("builtin items {e:?}"))?;
    Ok(Arc::new(items))
}

/// 计划里有农耕时，把农耕方块补进存档方块表末尾，已有的（单机存档带来的）保留原编号。
pub(in crate::authority) fn prepare_blocks(plan: &PackPlan, blocks: &mut Registry) -> Result<()> {
    if plan.contains(FARM_PACK) {
        ensure_farm_blocks(blocks)?;
    }
    Ok(())
}

/// 装配农耕宿主，并建好方块规则表：宿主接线时把农耕方块的破坏规格补进表里。
pub(in crate::authority) fn open(
    plan: &PackPlan,
    store: &mut dyn StateStore,
    items: &ItemRegistry,
    block_names: &[String],
    seed: i64,
    now: u64,
) -> Result<(Option<FarmServer>, Arc<BlockTable>)> {
    let farm = FarmServer::open(plan, store, items, block_names, seed, now)?;
    let mut table = BlockTable::build(block_names, items)?;
    if farm.is_some() {
        apply_specs(&mut table);
    }
    Ok((farm, Arc::new(table)))
}

impl FarmServer {
    /// 计划里有农耕且物品表认识农耕物品时装配。读不出的 `farm_plots` 域拒绝开服。
    pub(in crate::authority) fn open(
        plan: &PackPlan,
        store: &mut dyn StateStore,
        items: &ItemRegistry,
        block_names: &[String],
        seed: i64,
        now: u64,
    ) -> Result<Option<Self>> {
        if !plan.contains(FARM_PACK) {
            return Ok(None);
        }
        let known = [
            mw_mod_farm::host::SEED_WHEAT,
            mw_mod_farm::host::PRODUCE_WHEAT,
            mw_mod_farm::host::WOODEN_HOE,
        ];
        if known.iter().any(|key| items.id(key).is_none()) {
            eprintln!("mw-network: 物品表缺少农耕物品，农耕玩法包本次不接线");
            return Ok(None);
        }
        let mut host = FarmHost::new();
        let bytes = store.read_state(FARM_PLOTS_DOMAIN)?;
        host.load(bytes.as_deref())
            .map_err(|e| anyhow::anyhow!("{FARM_PLOTS_DOMAIN}: {e}"))?;
        let id = |name: &str| {
            block_names
                .iter()
                .position(|n| n == name)
                .map(|i| i as u32)
                .with_context(|| format!("存档方块表缺少 {name}"))
        };
        let mut ids = [0; 5];
        ids[0] = id(mw_mod_farm::host::FARMLAND_BLOCK)?;
        for (slot, name) in ids[1..]
            .iter_mut()
            .zip(mw_mod_farm::host::CROP_STAGE_BLOCKS)
        {
            *slot = id(name)?;
        }
        Ok(Some(Self {
            host,
            pending: None,
            weather: WeatherRegistry::new(),
            seed,
            water: grid::water_table(block_names)?,
            ids,
            last_ms: now,
            seen: BTreeSet::new(),
            revs: BTreeMap::new(),
            last_op: 0,
        }))
    }

    /// 写 `farm_plots` 域，字节与单机相同。
    pub(in crate::authority) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        store.write_state(FARM_PLOTS_DOMAIN, &self.host.save())?;
        Ok(())
    }
}
