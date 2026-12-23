//! 服务端的工厂线宿主：持有 `mw-factory-host` 的工厂状态与一份世界镜像，按游戏时间推进。
//!
//! 工厂规则只读 `mw_world::World`，而服务端的地形是区块快照，所以这里维护一份镜像：
//! 区块修订变了就逐格比对写入，由 `World` 自己产生方块事件，再交给 `FactoryState`。
//! 规则与单机共用 `mw-factory-host`，这里只做喂事件、推进与存取存档域。
//! 每个维度各有一份工厂宿主（见 `DimSlot`），日志域名额外维度带 `@维度标识`（窗口命令的日志域见 `factory/domain.rs`）；退回的货物排队后每刻提交一堆给掉落域（见 `factory_step`），流体只记数；
//! 物品管同步容器镜像，吸物箱直接通过两域交接写入权威容器；底座箱子每刻经缓存与物品管同步，储罐直接共用窗口的存储。

use super::terrain::TerrainSnapshot;
use anyhow::{anyhow, Result};
use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_save::StateStore;
use mw_world::{BlockPos, ChunkPos, World};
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
    /// 队首本次开服内无法落地的条目数。
    return_skip: usize,
    /// 没法落成掉落物的流体条目数，仅供诊断。
    pub(super) lost_fluids: u64,
    /// 开服时从存档读到的含工厂方块的区块，开服后先登记为常驻（见 `chunks.rs`）。
    resume: Vec<ChunkPos>,
    /// 物品管借用服务端箱子的同步记录。
    sync_chests: mw_factory_host::ChestSync,
    /// 服务端箱子的变化读到哪了。
    chests_seen: mw_mod_containers::Seen,
    /// 拍预演快照时带给浏览器的装配信息。
    origin: rehearsal::Origin,
    vault: Option<vault::ServerVault>,
    /// 控制器接着的熔炉。
    furnaces: furnaces::Furnaces,
}

impl FactoryHost {
    /// 工厂状态，搬载具上停放的内容时用。
    pub(super) fn state_mut(&mut self) -> &mut FactoryState {
        &mut self.state
    }

    /// 载具上的方块变化，坐标是口袋坐标。返回几台设备掉出了东西，正常是 0。
    pub(super) fn aboard_changed(&mut self, events: &[mw_world::WorldEvent]) -> usize {
        let left = self.state.aboard_changed(&self.mirror, events);
        left.iter().filter(|d| !d.items.is_empty()).count()
    }

    /// 载具上的一台设备没了：内容全倒出来，没有就是 `None`。`block` 是正在运转的那种方块。
    pub(super) fn discard_aboard(
        &mut self,
        pos: BlockPos,
        block: Option<mw_world::BlockId>,
    ) -> Vec<(u32, u32)> {
        let old = block.unwrap_or(mw_world::AIR);
        let gone = [mw_world::WorldEvent::BlockChanged {
            pos,
            old,
            new: mw_world::AIR,
        }];
        let mut out = Vec::new();
        if block.is_some() {
            let live = self.state.aboard_changed(&self.mirror, &gone);
            out.extend(live.into_iter().flat_map(|d| d.items));
        }
        let parked = self.state.discard(pos);
        out.extend(parked.into_iter().flat_map(|d| d.items));
        out
    }

    /// 同步地形、喂事件，退回的货物排队；不推进游戏时间。重放工厂记录前用它，
    /// 让机器先按当前世界登记，也不会在重放中途提交掉落。
    pub(super) fn sync_world(&mut self, snap: &TerrainSnapshot, revs: &BTreeMap<[i32; 3], u64>) {
        self.sync(snap, revs);
        let events = self.mirror.drain_events();
        self.vault_events(&events);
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

    /// 下一步控制器可能动到的熔炉，调用方先把它们补算到当前时刻。
    pub(super) fn furnaces_to_catch_up(&mut self) -> Vec<[i32; 3]> {
        self.furnaces.begin()
    }

    /// 熔星炉控制器（位置、朝向、是否成形），和结构的变化次数；后者没变时前者也没变。
    pub(super) fn star_forges(
        &self,
    ) -> (
        u64,
        impl Iterator<Item = (BlockPos, mw_forge_ring::Facing, bool)> + '_,
    ) {
        let structures = &self.state.structures;
        let list = structures.tracked_of(mw_forge_ring::STAR_FORGE_ID);
        (structures.changes(), list)
    }

    /// 镜像里有没有这一格，没有就是所在区块还没载入。
    pub(super) fn knows(&self, at: BlockPos) -> bool {
        mw_world::BlockAccess::block(&self.mirror, at).is_some()
    }

    /// 工厂状态，只读。
    pub(super) fn state(&self) -> &mw_factory_host::FactoryState {
        &self.state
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
            .note_source(server.changed_since(&mut self.chests_seen));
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
        self.state.craft_sites(&self.mirror, &mut self.containers);
        self.furnaces.refresh(server);
        self.state
            .tick_controllers(&self.mirror, &mut self.containers);
        let cooked = self.furnaces.write_back(server);
        self.tick_vault(dt);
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
        // 在箱子写回之后搬，免得被工厂的旧内容盖掉。
        let moved = self.tick_vault_ports(dt, server);
        Ok(back.touched || cooked || moved)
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
    #[cfg(test)]
    pub(super) fn next_drop(&mut self) -> Option<([i32; 3], String, u32)> {
        self.return_skip = self.return_skip.saturating_sub(1);
        self.pending.pop_front()
    }

    /// 写出全部工厂域，返回失败的域与原因。
    pub(super) fn save(&mut self, store: &mut dyn StateStore) -> Result<()> {
        let mut failed = self.state.save_domains(store);
        failed.extend(self.save_vault(store));
        domain::save_rev(self.rev, store)?;
        clock::save(self.last_ms, store)?;
        self.save_chunks(store)?;
        self.save_returns(store)?;
        if failed.is_empty() {
            Ok(())
        } else {
            Err(anyhow!("工厂状态没写成：{}", failed.join("、")))
        }
    }
}

pub(super) mod card;
pub(super) mod chest_source;
mod chunks;
mod clock;
mod domain;
mod furnaces;
pub(super) mod link;
mod open;
mod power_pages;
mod rehearsal;
mod replayed_returns;
mod rules;
mod sites;
mod vacuum;
pub(super) mod vault;
pub(super) use domain::{current_rev, redo};
#[cfg(test)]
mod cargo_codec_tests;
#[cfg(test)]
mod clock_tests;
#[cfg(test)]
mod cutter_tests;
#[cfg(test)]
mod domain_tests;
#[cfg(test)]
mod exec_tests;
#[cfg(test)]
mod link_tests;
#[cfg(test)]
mod locked_tank_tests;
#[cfg(test)]
mod look_tests;
#[cfg(test)]
mod pipe_tests;
#[cfg(test)]
mod plant_page_tests;
#[cfg(test)]
mod replay_chest_tests;
#[cfg(test)]
mod replay_clock_tests;
#[cfg(test)]
mod replay_conveyor_tests;
#[cfg(test)]
mod replay_equivalence_tests;
#[cfg(test)]
mod replay_feeder_tests;
#[cfg(test)]
mod replay_node_tests;
#[cfg(test)]
mod replay_tree_tests;
#[cfg(test)]
mod scan_tests;
#[cfg(test)]
mod site_tests;
#[cfg(test)]
mod specimen_tests;
#[cfg(test)]
mod station_page_tests;
#[cfg(test)]
mod tank_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod vacuum_tests;
#[cfg(test)]
mod vacuum_use_tests;
