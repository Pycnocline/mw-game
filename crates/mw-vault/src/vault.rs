//! 一张库网里的全部存储：盘架里的盘和外部容器，按优先级存取。

use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Deref, DerefMut};

use crate::index::{refusal, Access, Index, Mark};
use crate::media::{Medium, Refusal, Store};
use crate::Key;

/// 存储位置的稳定编号：盘用盘编号，外部容器用容器的实际编号。同一来源只计一次。
pub type StoreId = u64;
/// 外部存储接口的编号。
pub type PortId = u32;

/// 一个接口对容器的权限。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortAccess {
    pub read_only: bool,
}

#[derive(Clone, Debug)]
struct Slot {
    store: Store,
    /// 外部容器经哪些接口接入。盘没有接口，恒可见。
    ports: Option<BTreeMap<PortId, PortAccess>>,
}

impl Slot {
    fn visible(&self) -> bool {
        self.ports.as_ref().is_none_or(|p| !p.is_empty())
    }

    /// 至少有一条具有写权限的路径才能存入或取出。
    fn writable(&self) -> bool {
        self.access() == Access::Full
    }

    fn access(&self) -> Access {
        match &self.ports {
            None => Access::Full,
            Some(p) if p.values().any(|a| !a.read_only) => Access::Full,
            Some(p) if p.is_empty() => Access::Hidden,
            Some(_) => Access::ViewOnly,
        }
    }
}

/// 一次存入的汇总结果。`rest` 留在来源，不会销毁。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deposit {
    pub stored: u64,
    pub rest: u64,
    pub reason: Option<Refusal>,
}

/// 终端对一张网络库存的读写接口。独立的 [`Vault`] 和世界里的盘架各有一份实现，
/// 存取顺序都由 [`Index`] 决定。
pub trait Stock {
    /// 某种资源的可见总量。
    fn total(&self, medium: Medium, key: Key) -> u64;
    /// 全部可见种类及数量。
    fn listing(&self, medium: Medium) -> BTreeMap<Key, u64>;
    /// 按优先级存入，装不下的留在来源。
    fn insert(&mut self, medium: Medium, key: Key, n: u64) -> Deposit;
    /// 按优先级取出至多 `n`。
    fn extract(&mut self, medium: Medium, key: Key, n: u64) -> u64;
    /// 实际可取出的库存，制作规划只用这部分。只读来源不算。
    fn available(&self) -> BTreeMap<(Medium, Key), u64>;
}

#[derive(Clone, Debug, Default)]
pub struct Vault {
    slots: BTreeMap<StoreId, Slot>,
    index: Index,
}

/// 直接修改一个存储位置的凭据。持有期间该位置不在索引里，放手时按新内容重新登记。
pub struct StoreMut<'a> {
    vault: &'a mut Vault,
    id: StoreId,
}

impl<'a> StoreMut<'a> {
    fn new(vault: &'a mut Vault, id: StoreId) -> Self {
        vault.track(id, false);
        Self { vault, id }
    }
}

impl Deref for StoreMut<'_> {
    type Target = Store;

    fn deref(&self) -> &Store {
        &self.vault.slots[&self.id].store
    }
}

impl DerefMut for StoreMut<'_> {
    fn deref_mut(&mut self) -> &mut Store {
        let slot = self.vault.slots.get_mut(&self.id);
        &mut slot.expect("凭据只在位置存在时发放").store
    }
}

impl Drop for StoreMut<'_> {
    fn drop(&mut self) {
        self.vault.track(self.id, true);
    }
}

impl Vault {
    pub fn new() -> Self {
        Self::default()
    }

    /// 按当前状态登记或撤掉一个位置。改动权限或内容前撤掉，改完再登记。
    fn track(&mut self, id: StoreId, on: bool) {
        if let Some(s) = self.slots.get(&id) {
            if on {
                self.index.add(id, &s.store, s.access());
            } else {
                self.index.remove(id, &s.store, s.access());
            }
        }
    }

    /// 插入一张盘。编号已存在返回 `false`，原内容不动。
    pub fn add_disk(&mut self, id: StoreId, store: Store) -> bool {
        if self.slots.contains_key(&id) {
            return false;
        }
        self.slots.insert(id, Slot { store, ports: None });
        self.track(id, true);
        true
    }

    /// 取下一张盘，内容随盘带走，插回任一盘架原样可见。
    pub fn remove_disk(&mut self, id: StoreId) -> Option<Store> {
        self.slots.get(&id).filter(|s| s.ports.is_none())?;
        self.track(id, false);
        self.slots.remove(&id).map(|s| s.store)
    }

    /// 用一个接口接入外部容器。容器首次出现时用 `container` 建立，
    /// 之后同一容器的更多接口只是更多路径。
    pub fn attach(
        &mut self,
        id: StoreId,
        port: PortId,
        access: PortAccess,
        container: impl FnOnce() -> Store,
    ) {
        self.track(id, false);
        let slot = self.slots.entry(id).or_insert_with(|| Slot {
            store: container(),
            ports: Some(BTreeMap::new()),
        });
        if let Some(ports) = slot.ports.as_mut() {
            ports.insert(port, access);
        }
        self.track(id, true);
    }

    /// 拆掉一个接口。最后一个接口断开后容器从网络里消失，内容不删，重连后回来。
    pub fn detach(&mut self, id: StoreId, port: PortId) {
        self.track(id, false);
        if let Some(ports) = self.slots.get_mut(&id).and_then(|s| s.ports.as_mut()) {
            ports.remove(&port);
        }
        self.track(id, true);
    }

    /// 容器自己的内容变化时由容器通知网络，不做周期扫描。
    /// 每次调用都重新登记整个容器，耗时与种类数成正比，多项变化应合并到一次凭据里。
    pub fn container_mut(&mut self, id: StoreId) -> Option<StoreMut<'_>> {
        self.slots.get(&id).filter(|s| s.ports.is_some())?;
        Some(StoreMut::new(self, id))
    }

    pub fn store(&self, id: StoreId) -> Option<&Store> {
        self.slots.get(&id).map(|s| &s.store)
    }

    pub fn store_mut(&mut self, id: StoreId) -> Option<StoreMut<'_>> {
        self.slots.get(&id).filter(|s| s.ports.is_none())?;
        Some(StoreMut::new(self, id))
    }

    /// 网络里某种资源的可见总量。只读来源也计入，同一容器只计一次。
    pub fn total(&self, medium: Medium, key: Key) -> u64 {
        self.index.total(medium, key)
    }

    /// 制作规划只使用实际可取出的库存。终端的可见清单仍包括只读来源。
    pub fn available(&self) -> BTreeMap<(Medium, Key), u64> {
        self.index.available()
    }

    /// 全部可见种类及数量，终端据此列表。
    pub fn listing(&self, medium: Medium) -> BTreeMap<Key, u64> {
        self.index.listing(medium)
    }

    /// 存入：先按优先级从高到低，同优先级里已有该种资源的优先，再按编号升序。
    /// 可以分给多处，装不下的留在来源。
    pub fn insert(&mut self, medium: Medium, key: Key, n: u64) -> Deposit {
        let mut left = n;
        while left > 0 {
            let Some(id) = self.index.next_deposit(medium, key) else {
                break;
            };
            left -= self.change(id, key, |s| s.insert(key, left).taken);
        }
        let reason = (left > 0).then(|| {
            let seen = self.slots.values().filter(|s| s.visible());
            refusal(seen.map(|s| (s.writable(), &s.store)), medium, key)
        });
        Deposit {
            stored: n - left,
            rest: left,
            reason,
        }
    }

    /// 取出：先按优先级从低到高，同优先级按编号升序。高优先级通常是专用盘或缓冲区，
    /// 从低处先取能让它们保持满仓。只读来源取不出。
    pub fn extract(&mut self, medium: Medium, key: Key, n: u64) -> u64 {
        let mut got = 0;
        while got < n {
            let Some(id) = self.index.next_withdraw(medium, key) else {
                break;
            };
            got += self.change(id, key, |s| s.extract(key, n - got));
        }
        got
    }

    /// 就地改一个位置里的一种资源，并同步索引。
    fn change(&mut self, id: StoreId, key: Key, f: impl FnOnce(&mut Store) -> u64) -> u64 {
        let slot = self.slots.get_mut(&id).expect("索引只指向现有位置");
        let before = Mark::of(&slot.store, key);
        let n = f(&mut slot.store);
        self.index.moved(id, &slot.store, key, before);
        n
    }

    /// 可见的存储编号，供诊断和界面。
    pub fn ids(&self) -> BTreeSet<StoreId> {
        self.slots
            .iter()
            .filter(|(_, s)| s.visible())
            .map(|(&id, _)| id)
            .collect()
    }
}

impl Stock for Vault {
    fn total(&self, medium: Medium, key: Key) -> u64 {
        Vault::total(self, medium, key)
    }

    fn listing(&self, medium: Medium) -> BTreeMap<Key, u64> {
        Vault::listing(self, medium)
    }

    fn insert(&mut self, medium: Medium, key: Key, n: u64) -> Deposit {
        Vault::insert(self, medium, key, n)
    }

    fn extract(&mut self, medium: Medium, key: Key, n: u64) -> u64 {
        Vault::extract(self, medium, key, n)
    }

    fn available(&self) -> BTreeMap<(Medium, Key), u64> {
        Vault::available(self)
    }
}
