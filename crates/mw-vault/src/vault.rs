//! 一张库网里的全部存储：盘架里的盘和外部容器，按优先级存取。

use std::collections::{BTreeMap, BTreeSet};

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
        self.visible()
            && self
                .ports
                .as_ref()
                .is_none_or(|p| p.values().any(|a| !a.read_only))
    }
}

/// 一次存入的汇总结果。`rest` 留在来源，不会销毁。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deposit {
    pub stored: u64,
    pub rest: u64,
    pub reason: Option<Refusal>,
}

#[derive(Clone, Debug, Default)]
pub struct Vault {
    slots: BTreeMap<StoreId, Slot>,
}

impl Vault {
    pub fn new() -> Self {
        Self::default()
    }

    /// 插入一张盘。编号已存在返回 `false`，原内容不动。
    pub fn add_disk(&mut self, id: StoreId, store: Store) -> bool {
        if self.slots.contains_key(&id) {
            return false;
        }
        self.slots.insert(id, Slot { store, ports: None });
        true
    }

    /// 取下一张盘，内容随盘带走，插回任一盘架原样可见。
    pub fn remove_disk(&mut self, id: StoreId) -> Option<Store> {
        match self.slots.get(&id) {
            Some(s) if s.ports.is_none() => self.slots.remove(&id).map(|s| s.store),
            _ => None,
        }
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
        let slot = self.slots.entry(id).or_insert_with(|| Slot {
            store: container(),
            ports: Some(BTreeMap::new()),
        });
        if let Some(ports) = slot.ports.as_mut() {
            ports.insert(port, access);
        }
    }

    /// 拆掉一个接口。最后一个接口断开后容器从网络里消失，内容不删，重连后回来。
    pub fn detach(&mut self, id: StoreId, port: PortId) {
        if let Some(ports) = self.slots.get_mut(&id).and_then(|s| s.ports.as_mut()) {
            ports.remove(&port);
        }
    }

    /// 容器自己的内容变化时由容器通知网络，不做周期扫描。
    pub fn container_mut(&mut self, id: StoreId) -> Option<&mut Store> {
        self.slots
            .get_mut(&id)
            .filter(|s| s.ports.is_some())
            .map(|s| &mut s.store)
    }

    pub fn store(&self, id: StoreId) -> Option<&Store> {
        self.slots.get(&id).map(|s| &s.store)
    }

    pub fn store_mut(&mut self, id: StoreId) -> Option<&mut Store> {
        self.slots
            .get_mut(&id)
            .filter(|s| s.ports.is_none())
            .map(|s| &mut s.store)
    }

    fn visible_of(&self, medium: Medium) -> impl Iterator<Item = &Slot> {
        self.slots
            .values()
            .filter(move |s| s.visible() && s.store.medium == medium)
    }

    /// 网络里某种资源的可见总量。只读来源也计入，同一容器只计一次。
    pub fn total(&self, medium: Medium, key: Key) -> u64 {
        self.visible_of(medium).map(|s| s.store.count(key)).sum()
    }

    /// 制作规划只使用实际可取出的库存。终端的可见清单仍包括只读来源。
    pub fn available(&self) -> BTreeMap<(Medium, Key), u64> {
        let mut out = BTreeMap::new();
        for slot in self
            .slots
            .values()
            .filter(|s| s.writable() && !s.store.read_only)
        {
            for (k, n) in slot.store.contents() {
                let count = out.entry((slot.store.medium, k)).or_insert(0u64);
                *count = count.saturating_add(n);
            }
        }
        out
    }

    /// 全部可见种类及数量，终端据此列表。
    pub fn listing(&self, medium: Medium) -> BTreeMap<Key, u64> {
        let mut out = BTreeMap::new();
        for s in self.visible_of(medium) {
            for (k, n) in s.store.contents() {
                *out.entry(k).or_insert(0) += n;
            }
        }
        out
    }

    /// 存入：先按优先级从高到低，同优先级里已有该种资源的优先，再按编号升序。
    /// 可以分给多处，装不下的留在来源。
    pub fn insert(&mut self, medium: Medium, key: Key, n: u64) -> Deposit {
        let mut order: Vec<(StoreId, i8, bool)> = self
            .slots
            .iter()
            .filter(|(_, s)| s.writable() && s.store.medium == medium)
            .map(|(&id, s)| (id, s.store.priority, s.store.count(key) > 0))
            .collect();
        order.sort_by_key(|&(id, p, has)| (std::cmp::Reverse(p), !has, id));
        let mut left = n;
        for (id, _, _) in order {
            if left == 0 {
                break;
            }
            if let Some(s) = self.slots.get_mut(&id) {
                left -= s.store.insert(key, left).taken;
            }
        }
        let reason = (left > 0).then(|| self.why_not(medium, key));
        Deposit {
            stored: n - left,
            rest: left,
            reason,
        }
    }

    /// 没存完时的整体原因：优先报总量或种类，其次只读，最后是白名单不收。
    fn why_not(&self, medium: Medium, key: Key) -> Refusal {
        let mut found = Refusal::NotAllowed;
        for s in self.visible_of(medium) {
            if !s.writable() {
                found = Refusal::ReadOnly;
            } else if let Some(r) = s.store.room_for(key, 1).reason {
                if r != Refusal::NotAllowed {
                    return r;
                }
            }
        }
        found
    }

    /// 取出：先按优先级从低到高，同优先级按编号升序。高优先级通常是专用盘或缓冲区，
    /// 从低处先取能让它们保持满仓。只读来源取不出。
    pub fn extract(&mut self, medium: Medium, key: Key, n: u64) -> u64 {
        let mut order: Vec<(StoreId, i8)> = self
            .slots
            .iter()
            .filter(|(_, s)| s.writable() && s.store.medium == medium && s.store.count(key) > 0)
            .map(|(&id, s)| (id, s.store.priority))
            .collect();
        order.sort_by_key(|&(id, p)| (p, id));
        let mut got = 0;
        for (id, _) in order {
            if got == n {
                break;
            }
            got += self
                .slots
                .get_mut(&id)
                .map_or(0, |s| s.store.extract(key, n - got));
        }
        got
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
