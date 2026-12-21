//! 服务端的工厂线宿主：持有 `mw-factory-host` 的工厂状态与一份世界镜像，按游戏时间推进。
//!
//! 工厂规则只读 `mw_world::World`，而服务端的地形是区块快照，所以这里维护一份镜像：
//! 区块修订变了就逐格比对写入，由 `World` 自己产生方块事件，再交给 `FactoryState`。
//! 规则与单机共用 `mw-factory-host`，这里只做喂事件、推进与存取存档域。
//! 每个维度各有一份工厂宿主（见 `DimSlot`），日志域名额外维度带 `@维度标识`（窗口命令的日志域见 `factory/domain.rs`）；退回的货物排队后每刻提交一堆给掉落域（见 `factory_step`），流体只记数；
//! 底座箱子每刻经缓存与物品管同步，储罐直接共用窗口的存储。

use super::terrain::TerrainSnapshot;
use anyhow::{anyhow, Result};
use mw_factory_host::FactoryState;
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_mod_logistics::site::Containers;
use mw_save::{DirStore, StateStore};
use mw_world::{BlockPos, ChunkPos, LocalPos, Registry, World, CHUNK_SIZE};
use std::collections::{BTreeMap, VecDeque};

pub(super) struct FactoryHost {
    state: FactoryState,
    mirror: World,
    seen: BTreeMap<ChunkPos, u64>,
    containers: Containers,
    last_ms: u64,
    /// 工厂域修订：每次有写入的窗口操作加一，跨重启稳定（存档域 `authority-factory-rev`）。
    rev: u64,
    /// 等着落成掉落物的货物（方块坐标、物品键、件数），每刻最多提交一堆。
    pending: VecDeque<([i32; 3], String, u32)>,
    /// 没法落成掉落物的流体条目数，仅供诊断。
    pub(super) lost_fluids: u64,
    /// 开服时从存档读到的含工厂方块的区块，开服后先登记为常驻（见 `chunks.rs`）。
    resume: Vec<ChunkPos>,
    /// 物品管借用服务端箱子的同步记录。
    sync_chests: mw_factory_host::ChestSync,
}

impl FactoryHost {
    /// 按装配计划开服：计划里没有机器包时为 `None`。物品与配方表按计划另建一份，编号与玩家背包用的一致。
    pub(super) fn for_plan(
        plan: &mw_runtime::PackPlan,
        registry: &Registry,
        (seed, now_ms): (i64, u64),
        store: &mut DirStore,
    ) -> Result<Option<Self>> {
        if !plan.contains("machine") {
            return Ok(None);
        }
        let (items, recipes) = super::pack_wire::build(plan)?;
        let rev = domain::load_rev(store)?;
        let saved_chunks = chunks::load(store)?;
        let clock = clock::load(store)?.unwrap_or(now_ms);
        let mut host = Self::open(registry, items, &recipes, seed, Some(store), clock);
        if let Some(h) = host.as_mut() {
            h.rev = rev;
            h.resume = match saved_chunks {
                Some(list) => list,
                None => h.scan_saved(store),
            };
        }
        Ok(host)
    }

    /// 开服时装配；方块表缺少机器方块（旧存档、纯底座）时返回 `None`，服务端照常运行。
    pub(super) fn open(
        registry: &Registry,
        items: ItemRegistry,
        recipes: &RecipeRegistry,
        seed: i64,
        store: Option<&mut DirStore>,
        now_ms: u64,
    ) -> Option<Self> {
        let mut store = store;
        let (state, _) =
            match FactoryState::open(registry, items, recipes, seed, store.as_deref_mut()) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("mw-network: 工厂线未装配：{e}");
                    return None;
                }
            };
        let mut state = state;
        let packs = mw_packs::pack_sites();
        let bindings: Vec<mw_factory_host::SiteBinding> = packs
            .sites
            .iter()
            .map(|s| mw_factory_host::SiteBinding {
                block: s.block,
                target: s.target,
                place_args: s.place_args,
            })
            .collect();
        if let Err(e) = state.install_sites(&packs.modules, &bindings, registry) {
            eprintln!("mw-network: 站点宿主未装配：{e}");
        }
        let mut host = Self {
            state,
            mirror: World::new(),
            seen: BTreeMap::new(),
            containers: Containers::new(registry, 64),
            last_ms: now_ms,
            rev: 0,
            pending: VecDeque::new(),
            lost_fluids: 0,
            resume: Vec::new(),
            sync_chests: Default::default(),
        };
        if let Some(store) = store {
            if let Err(e) = host.state.align(now_ms, store) {
                eprintln!("mw-network: 工厂状态对齐失败，已跳过：{e}");
            }
        }
        Some(host)
    }

    /// 刚提交的使用方块留下的提示编码；没有提示为 0。联机回执借 `placements` 位带给客户端。
    pub(super) fn take_use_notice(&mut self) -> u64 {
        self.state
            .industry
            .take_notice()
            .map_or(0, mw_mod_factory::use_notice_code)
    }

    #[cfg(test)]
    pub(super) fn state_mut(&mut self) -> &mut FactoryState {
        &mut self.state
    }

    /// 把快照里的新区块与已变区块同步进镜像，再处理产生的方块事件。
    fn sync(&mut self, snap: &TerrainSnapshot, revs: &BTreeMap<[i32; 3], u64>) {
        for (&pos, chunk) in &snap.chunks {
            let rev = revs.get(&[pos.x, pos.y, pos.z]).copied().unwrap_or(0);
            if self.mirror.chunk(pos).is_none() {
                self.mirror.insert_chunk(pos, chunk.clone());
            } else if self.seen.get(&pos) != Some(&rev) {
                for x in 0..CHUNK_SIZE as u8 {
                    for y in 0..CHUNK_SIZE as u8 {
                        for z in 0..CHUNK_SIZE as u8 {
                            let local = LocalPos::new(x, y, z);
                            let new = chunk.get(local);
                            let at = BlockPos::new(
                                pos.x * CHUNK_SIZE + i32::from(x),
                                pos.y * CHUNK_SIZE + i32::from(y),
                                pos.z * CHUNK_SIZE + i32::from(z),
                            );
                            if self.mirror.chunk(pos).is_some_and(|c| c.get(local) != new) {
                                self.mirror.set_block(at, new);
                            }
                        }
                    }
                }
            }
            self.seen.insert(pos, rev);
        }
    }

    /// 同步地形、喂事件，退回的货物排队；不推进游戏时间。重放工厂记录前用它，
    /// 让机器先按当前世界登记，也不会在重放中途提交掉落。
    pub(super) fn sync_world(&mut self, snap: &TerrainSnapshot, revs: &BTreeMap<[i32; 3], u64>) {
        self.sync(snap, revs);
        let events = self.mirror.drain_events();
        // 服务端同单机一样，箱子由宿主提供，液管直连窗口和存档使用的储罐。
        let dropped =
            self.state
                .on_events_with_chests(&self.mirror, &events, &events, &mut self.containers);
        for d in &dropped {
            self.lost_fluids += d.fluids.len() as u64;
            for &(id, count) in &d.items {
                let items = self.state.industry.items();
                if (id as usize) < items.len() && count > 0 {
                    let key = items.get(mw_items::ItemId(id)).key.clone();
                    self.pending
                        .push_back(([d.pos.x, d.pos.y, d.pos.z], key, count));
                }
            }
        }
    }

    /// 设备部件该换的外观（位置，方块编号），由服务端写进地形；每刻按镜像重算，没写成下一刻再来。
    pub(super) fn take_looks(&mut self) -> Vec<(BlockPos, mw_world::BlockId)> {
        self.state.take_block_edits(&self.mirror)
    }

    /// 工厂时钟（游戏毫秒）。
    pub(super) fn clock_ms(&self) -> u64 {
        self.last_ms
    }

    /// 同 [`Self::step`]，物品管借用服务端的箱子：推进前刷新箱子内容，推进后写回变化的格子。
    /// 返回是否改过服务端箱子；放不下的货物排进落地队列。
    pub(super) fn step_chests(
        &mut self,
        snap: &TerrainSnapshot,
        revs: &BTreeMap<[i32; 3], u64>,
        now_ms: u64,
        server: &mut mw_mod_containers::Containers,
    ) -> Result<bool> {
        self.bind_locks(&server.locks);
        self.sync_chests
            .clear_removed(&self.containers, &chest_source::ServerChests(server));
        self.sync_world(snap, revs);
        self.sync_chests
            .refresh(&self.containers, &chest_source::ServerChests(server));
        let dt = now_ms.saturating_sub(self.last_ms);
        self.last_ms = self.last_ms.max(now_ms);
        self.state
            .advance(dt)
            .map_err(|e| anyhow!("factory advance {e}"))?;
        let back = self
            .sync_chests
            .write_back(&self.containers, &mut chest_source::ServerChests(server));
        for (pos, item, count) in back.overflow {
            let items = self.state.industry.items();
            if (item as usize) < items.len() {
                let key = items.get(mw_items::ItemId(item)).key.clone();
                self.pending.push_back(([pos.x, pos.y, pos.z], key, count));
            }
        }
        Ok(back.touched)
    }

    /// 宿主每刻调用：同步地形、喂事件、推进到服务端当前游戏时间。不借箱子，测试用。
    #[cfg(test)]
    pub(super) fn step(
        &mut self,
        snap: &TerrainSnapshot,
        revs: &BTreeMap<[i32; 3], u64>,
        now_ms: u64,
    ) -> Result<()> {
        self.sync_world(snap, revs);
        let dt = now_ms.saturating_sub(self.last_ms);
        // 工厂钟只前进：重放后可能领先世界钟，世界追上之前工厂不动。
        self.last_ms = self.last_ms.max(now_ms);
        self.state
            .advance(dt)
            .map_err(|e| anyhow!("factory advance {e}"))
    }

    /// 取走下一堆待落地的货物。
    pub(super) fn next_drop(&mut self) -> Option<([i32; 3], String, u32)> {
        self.pending.pop_front()
    }

    /// 放回没提交成的货物，排在最前。
    pub(super) fn requeue(&mut self, drop: ([i32; 3], String, u32)) {
        self.pending.push_front(drop);
    }

    /// 写出全部工厂域，返回失败的域与原因。
    pub(super) fn save(&mut self, store: &mut dyn StateStore) -> Result<()> {
        let failed = self.state.save_domains(store);
        domain::save_rev(self.rev, store)?;
        clock::save(self.last_ms, store)?;
        self.save_chunks(store)?;
        if failed.is_empty() {
            Ok(())
        } else {
            Err(anyhow!("工厂状态没写成：{}", failed.join("、")))
        }
    }
}

mod chest_source;
mod chunks;
mod clock;
mod domain;
pub(super) use domain::{current_rev, redo};
#[cfg(test)]
mod cargo_codec_tests;
#[cfg(test)]
mod clock_tests;
#[cfg(test)]
mod domain_tests;
#[cfg(test)]
mod exec_tests;
#[cfg(test)]
mod locked_tank_tests;
#[cfg(test)]
mod look_tests;
#[cfg(test)]
mod pipe_tests;
#[cfg(test)]
mod replay_chest_tests;
#[cfg(test)]
mod replay_clock_tests;
#[cfg(test)]
mod replay_equivalence_tests;
#[cfg(test)]
mod replay_node_tests;
#[cfg(test)]
mod replay_tree_tests;
#[cfg(test)]
mod scan_tests;
#[cfg(test)]
mod site_tests;
#[cfg(test)]
mod tank_tests;
#[cfg(test)]
mod tests;
