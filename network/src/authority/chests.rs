//! 宿主持有的容器状态：箱子与遗物箱由服务端独占，写入只经 `run_base` 的暂存差量与提交。
//!
//! 存档沿用 `chests` v3 编码（`Containers::encode` / `decode`）；读到 v1、v2 时先迁成 v3
//! （见 `chests_migrate`），并随下次存档写回，迁移失败同样拒绝开服。域修订另存一个八字节的
//! `authority-chests-rev`：它是整个容器域的计数，每次有写入的操作加一，交接日志按它判断
//! “已含 / 未含”。两个域和玩家分片、世界批次同批提交，所以日志里 `applied_upto` 之后的
//! 记录一定不在已存的容器里。损坏的域拒绝开服，不当作空处理。

use super::block_table::BlockTable;
use super::chests_migrate;
use super::chests_view::ChestSnap;
use super::handoff_hook::Part;
use anyhow::{anyhow, bail, Result};
use mw_items::ItemRegistry;
use mw_mod_containers::{
    commit, Containers, ContainersDomain, ContainersRead, ContainersStage, Intent, Kind,
    CHEST_SLOTS, CONTAINERS_ID, FURNACE_SLOTS,
};
use mw_runtime::action::{Domain, Stage};
use mw_save::paged::PageLedger;
use mw_save::paged_entries::{read_records, write_records};
use mw_save::{StateStore, WorldMeta};
use mw_world::BlockId;
use std::sync::Arc;

/// 容器内容的存档域名，与客户端存档一致。
pub(super) const CHESTS_STATE: &str = "chests";
/// 容器域修订的存档域名。
pub(super) const CHESTS_REV_STATE: &str = "authority-chests-rev";

/// 容器状态加域修订。
pub(super) struct ChestHost {
    pub(super) containers: Containers,
    /// 整个容器域的修订，跨重启稳定。
    rev: u64,
    /// 已落盘的修订，与当前不同即为脏。
    saved: u64,
    /// 域是从旧版编码迁来的：内容未变也要在下次存档写成 v3。
    migrated: bool,
    /// 熔炉的补算状态：配方、各炉已算到的游戏时间、是否有未落盘的补算结果。
    pub(super) sim: super::chests_furnace::FurnaceSim,
    /// 箱子域的页账本。
    pages: PageLedger,
}

impl ChestHost {
    /// 空状态，用于没有存档的宿主（测试）。
    #[cfg(test)]
    pub(super) fn new(items: Arc<ItemRegistry>) -> Self {
        Self {
            containers: Containers::new(items),
            rev: 0,
            saved: 0,
            migrated: false,
            sim: Default::default(),
            pages: Default::default(),
        }
    }

    /// 读存档域。没有该域则为空；v1、v2 先迁成 v3，随下次存档写回；
    /// 域存在但无法迁移或解码一律报错，拒绝开服。`meta` 是存盘原样的世界元数据。
    pub(super) fn load(
        store: &mut dyn StateStore,
        items: Arc<ItemRegistry>,
        meta: &WorldMeta,
    ) -> Result<Self> {
        let mut migrated = false;
        let mut pages = PageLedger::default();
        let containers = match read_records(store, CHESTS_STATE, &mut pages)? {
            Some(mut bytes) => {
                if chests_migrate::is_legacy(&bytes) {
                    bytes = chests_migrate::to_v3(&bytes, meta, &items)
                        .map_err(|e| anyhow!("{CHESTS_STATE} 旧版存档无法迁移：{e}"))?;
                    migrated = true;
                }
                Containers::decode(&bytes, items)
                    .map_err(|e| anyhow!("{CHESTS_STATE} 存档域损坏：{e}"))?
            }
            None => Containers::new(items),
        };
        let mut containers = containers;
        use mw_mod_containers::disposal::{Disposals, DISPOSAL_STATE};
        if let Some(bytes) = store.read_state(DISPOSAL_STATE)? {
            containers.disposals =
                Disposals::decode(&bytes, containers.items()).map_err(anyhow::Error::msg)?;
        }
        if let Some(bytes) = store.read_state(mw_mod_containers::LOCKS_STATE)? {
            containers.locks = mw_mod_containers::Locks::decode(&bytes)
                .map_err(|e| anyhow!("容器锁存档损坏：{e}"))?;
        }
        if let Some(bytes) = store.read_state(super::chests_furnace::FURNACES_STATE)? {
            containers
                .decode_furnaces(&bytes)
                .map_err(|e| anyhow!("furnaces 存档域损坏：{e}"))?;
        }
        let rev = match store.read_state(CHESTS_REV_STATE)? {
            Some(bytes) => u64::from_le_bytes(
                bytes
                    .as_slice()
                    .try_into()
                    .map_err(|_| anyhow!("{CHESTS_REV_STATE} 存档域长度不是 8 字节"))?,
            ),
            None => 0,
        };
        Ok(Self {
            containers,
            rev,
            saved: rev,
            migrated,
            sim: Default::default(),
            pages,
        })
    }

    /// 没有待写回的内容（测试用）。
    #[cfg(test)]
    pub(super) fn clone_clean(&self) -> bool {
        self.rev == self.saved && !self.migrated && !self.sim.dirty
    }

    /// 本宿主的物品表。
    pub(super) fn items(&self) -> &Arc<ItemRegistry> {
        self.containers.items()
    }

    /// 容器域修订。
    pub(super) fn rev(&self) -> u64 {
        self.rev
    }

    /// 某坐标的修订，从未写过为 0；回执用它。
    pub(super) fn pos_rev(&self, pos: [i32; 3]) -> u64 {
        self.containers.revision(pos)
    }

    /// 某坐标的容器与物品表，只读查询用。
    pub(super) fn lookup(
        &self,
        pos: [i32; 3],
    ) -> (Option<&mw_mod_containers::Chest>, &Arc<ItemRegistry>) {
        (self.containers.get(pos), self.containers.items())
    }

    /// 只含 `cells` 处容器的只读副本，成本与世界大小无关。
    pub(super) fn snap(&self, cells: &[[i32; 3]]) -> ChestSnap {
        ChestSnap::copy(&self.containers, cells)
    }

    /// 放置了带容器的方块（箱子）时，把创建空容器补进同一次提交的差量。
    ///
    /// 动作已核对放置和归属，空槽位由宿主一并补上。
    /// 该坐标已有容器（方块被其他途径移除后遗留）时沿用它，不覆盖里面的东西。
    pub(super) fn create_placed(
        &self,
        table: &BlockTable,
        placed: &[([i32; 3], BlockId)],
        stage: &mut ContainersStage,
    ) -> Result<()> {
        for &(pos, block) in placed {
            let Some(spec) = table.spec(block) else {
                continue;
            };
            let slots = mw_mod_containers::lock_slots(&spec.name);
            let drawer = mw_mod_containers::drawer_spec(&spec.name);
            if spec.container.is_none() && slots.unwrap_or(0) == 0 {
                continue;
            }
            let snap = self.snap(&[pos]);
            if snap.chest(pos).is_some() {
                continue;
            }
            // 抽屉柜带上每格容量（换算抽屉再带换算标记）。
            if let Some(drawer) = drawer {
                stage.create_drawer(pos, drawer);
                continue;
            }
            let furnace = table.spec(block).and_then(|s| s.container)
                == Some(mw_mod_terrain::ContainerKind::Furnace);
            let intent = Intent::Create {
                pos,
                kind: if furnace { Kind::Furnace } else { Kind::Chest },
                slots: if furnace {
                    FURNACE_SLOTS
                } else {
                    slots.unwrap_or(CHEST_SLOTS)
                } as u32,
            };
            let checked = ContainersDomain::check(&snap, &intent)
                .map_err(|r| anyhow!("create rejected: {r:?}"))?;
            ContainersDomain::apply(&snap, stage, &checked.plan)
                .map_err(|r| anyhow!("create rejected: {r:?}"))?;
        }
        Ok(())
    }

    /// 提交已核对的差量（不可失败）。空差量不改修订。
    pub(super) fn commit(&mut self, stage: ContainersStage, now_ms: u64) {
        if Stage::is_empty(&stage) {
            return;
        }
        self.catch_up_written(&stage, now_ms);
        let written: Vec<_> = stage.writes().map(|(p, w)| (*p, w.clone())).collect();
        let moves = stage.moves().to_vec();
        commit(&mut self.containers, stage, now_ms);
        self.rev += 1;
        self.after_commit(&written, now_ms);
        self.after_moves(&moves);
    }

    /// 差量对应的日志部分；差量为空时没有。
    pub(super) fn part(&self, stage: &ContainersStage) -> Option<Part> {
        if Stage::is_empty(stage) {
            return None;
        }
        Some(Part {
            name: CONTAINERS_ID.to_owned(),
            pre: self.rev,
            post: self.rev + 1,
            stage: Stage::encode(stage),
        })
    }

    /// 在世界批次内预写。没有改动不写；返回要在批次成功后登记的修订。
    pub(super) fn stage_save(&mut self, store: &mut dyn StateStore) -> Result<Option<u64>> {
        if self.rev == self.saved && !self.migrated && !self.sim.dirty {
            return Ok(None);
        }
        let Ok(chests) = self.containers.encode_records() else {
            bail!("容器无法编码，保持脏状态");
        };
        let furnaces = self
            .containers
            .encode_furnaces()
            .map_err(|e| anyhow!("熔炉无法编码，保持脏状态：{e}"))?;
        store.write_state(super::chests_furnace::FURNACES_STATE, &furnaces)?;
        let records = self
            .containers
            .disposals
            .encode()
            .map_err(anyhow::Error::msg)?;
        store.write_state(mw_mod_containers::disposal::DISPOSAL_STATE, &records)?;
        let locks = self.containers.locks.encode().map_err(|e| anyhow!(e))?;
        store.write_state(mw_mod_containers::LOCKS_STATE, &locks)?;
        let chests: Vec<_> = chests
            .into_iter()
            .map(|([x, y, z], bytes)| (mw_world::BlockPos::new(x, y, z), bytes))
            .collect();
        let version = mw_mod_containers::VERSION;
        write_records(store, CHESTS_STATE, version, &chests, &mut self.pages)?;
        store.write_state(CHESTS_REV_STATE, &self.rev.to_le_bytes())?;
        // 写盘期间的补算会重新标上，所以在取状态时清，不等写完。
        self.sim.dirty = false;
        Ok(Some(self.rev))
    }

    /// 工厂线改过箱子内容（不经差量、不改域修订）：下次存档要写出。
    pub(super) fn mark_external(&mut self) {
        self.sim.dirty = true;
    }

    /// 批次成功后登记已存修订。
    pub(super) fn mark_saved(&mut self, rev: u64) {
        self.saved = rev;
        self.migrated = false;
    }

    /// 那一批没能提交：下次要写出。
    pub(super) fn save_failed(&mut self) {
        self.sim.dirty = true;
    }
}

#[cfg(test)]
mod tests;
