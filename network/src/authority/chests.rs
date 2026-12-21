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
        let containers = match store.read_state(CHESTS_STATE)? {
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
    /// base 的使用方块操作表只改玩家与地形，容器创建由宿主在核对通过后补上。
    /// 该坐标已有容器（方块被其他途径移除后遗留）时沿用它，不覆盖里面的东西。
    pub(super) fn create_placed(
        &self,
        table: &BlockTable,
        placed: &[([i32; 3], BlockId)],
        stage: &mut ContainersStage,
    ) -> Result<()> {
        for &(pos, block) in placed {
            if table.spec(block).is_none_or(|s| s.container.is_none()) {
                continue;
            }
            let snap = self.snap(&[pos]);
            if snap.chest(pos).is_some() {
                continue;
            }
            let furnace = table.spec(block).and_then(|s| s.container)
                == Some(mw_mod_terrain::ContainerKind::Furnace);
            let intent = Intent::Create {
                pos,
                kind: if furnace { Kind::Furnace } else { Kind::Chest },
                slots: if furnace { FURNACE_SLOTS } else { CHEST_SLOTS } as u32,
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
        commit(&mut self.containers, stage, now_ms);
        self.rev += 1;
        self.after_commit(&written, now_ms);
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
    pub(super) fn stage_save(&self, store: &mut dyn StateStore) -> Result<Option<u64>> {
        if self.rev == self.saved && !self.migrated && !self.sim.dirty {
            return Ok(None);
        }
        let Ok(bytes) = self.containers.encode() else {
            bail!("容器无法编码，保持脏状态");
        };
        let furnaces = self
            .containers
            .encode_furnaces()
            .map_err(|e| anyhow!("熔炉无法编码，保持脏状态：{e}"))?;
        store.write_state(super::chests_furnace::FURNACES_STATE, &furnaces)?;
        store.write_state(CHESTS_STATE, &bytes)?;
        store.write_state(CHESTS_REV_STATE, &self.rev.to_le_bytes())?;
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
        self.sim.dirty = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_runtime::MemoryStore;

    fn items() -> Arc<ItemRegistry> {
        Arc::new(mw_sandbox::builtin().unwrap().0)
    }

    /// 在 `[1, 2, 3]` 创建一个空箱子的差量。
    fn created(host: &ChestHost) -> ContainersStage {
        let snap = host.snap(&[[1, 2, 3]]);
        let intent = Intent::Create {
            pos: [1, 2, 3],
            kind: Kind::Chest,
            slots: CHEST_SLOTS as u32,
        };
        let checked = ContainersDomain::check(&snap, &intent).unwrap();
        let mut stage = ContainersStage::default();
        ContainersDomain::apply(&snap, &mut stage, &checked.plan).unwrap();
        stage
    }

    #[test]
    fn a_missing_domain_is_empty_and_a_clean_host_writes_nothing() {
        let mut store = MemoryStore::default();
        let host = ChestHost::load(&mut store, items(), &WorldMeta::default()).unwrap();
        assert_eq!(host.rev(), 0);
        assert!(host.stage_save(&mut store).unwrap().is_none());
        assert!(store.read_state(CHESTS_STATE).unwrap().is_none());
    }

    #[test]
    fn commits_bump_the_revision_and_save_only_when_dirty_then_round_trip() {
        let reg = items();
        let mut store = MemoryStore::default();
        let mut host = ChestHost::load(&mut store, reg.clone(), &WorldMeta::default()).unwrap();
        let stage = created(&host);
        let part = host.part(&stage).unwrap();
        assert_eq!((part.pre, part.post), (0, 1));
        host.commit(stage, 0);
        assert_eq!((host.rev(), host.pos_rev([1, 2, 3])), (1, 1));
        assert!(host.part(&ContainersStage::default()).is_none());
        host.commit(ContainersStage::default(), 0);
        assert_eq!(host.rev(), 1, "空差量不改修订");
        let rev = host.stage_save(&mut store).unwrap();
        assert_eq!(rev, Some(1));
        host.mark_saved(1);
        assert!(
            host.stage_save(&mut store).unwrap().is_none(),
            "清脏后不再写"
        );
        let back = ChestHost::load(&mut store, reg, &WorldMeta::default()).unwrap();
        assert_eq!(back.rev(), 1);
        assert_eq!(
            back.snap(&[[1, 2, 3]])
                .chest([1, 2, 3])
                .unwrap()
                .slots()
                .len(),
            CHEST_SLOTS
        );
    }

    #[test]
    fn corrupt_or_malformed_domains_are_refused_not_treated_as_empty() {
        let mut store = MemoryStore::default();
        store.write_state(CHESTS_STATE, b"\x03junk").unwrap();
        let err = ChestHost::load(&mut store, items(), &WorldMeta::default())
            .err()
            .unwrap();
        assert!(err.to_string().contains("chests"), "{err}");
        let mut store = MemoryStore::default();
        store.write_state(CHESTS_REV_STATE, &[1, 2, 3]).unwrap();
        assert!(ChestHost::load(&mut store, items(), &WorldMeta::default()).is_err());
    }
}
