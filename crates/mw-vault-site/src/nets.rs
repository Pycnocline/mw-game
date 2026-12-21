//! 盘架上的合并库存：每张用过的网络保留一份索引，盘仍归盘架持有。
//!
//! 一个盘架可以同时挨着两张互不相连的网，所以同一张盘可能登记在几份索引里。
//! 盘的任何变化都经过 [`Nets::track`] 或 [`NetStock`]，同步到所有相关索引。

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use mw_vault::index::{refusal, Access, Index, Mark};
use mw_vault::media::{Medium, Store};
use mw_vault::vault::{Deposit, Stock, StoreId};
use mw_vault::Key;
use mw_world::BlockPos;

use crate::racks::{Disk, Racks, SLOTS};
use crate::topology::RackList;

/// 断开的网络最多留几份索引。拆一格线缆再接回来时直接沿用，不必重建。
const IDLE_KEPT: usize = 4;

type Slots = BTreeMap<BlockPos, [Option<Disk>; SLOTS]>;

#[derive(Clone, Debug)]
struct View {
    list: RackList,
    /// 盘架首个盘位的存储编号，用来从编号找回盘架。
    base: BTreeMap<StoreId, BlockPos>,
    index: Index,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Nets {
    views: BTreeMap<u32, View>,
    by_list: BTreeMap<RackList, u32>,
    by_rack: BTreeMap<BlockPos, Vec<u32>>,
    next: u32,
    /// 名单已不存在、暂时留着的索引，按断开先后。
    idle: VecDeque<u32>,
}

fn disks(slots: &Slots, rack: BlockPos) -> impl Iterator<Item = (StoreId, &Disk)> {
    let all = slots.get(&rack).into_iter().flatten().enumerate();
    all.filter_map(move |(i, d)| Some((Racks::store_id(rack, i), d.as_ref()?)))
}

/// 各盘架的首个存储编号。有两个盘架编号相同时为 `None`。
fn bases(list: &RackList) -> Option<BTreeMap<StoreId, BlockPos>> {
    let base: BTreeMap<_, _> = list.iter().map(|&p| (Racks::store_id(p, 0), p)).collect();
    (base.len() == list.len()).then_some(base)
}

impl Nets {
    /// 取得名单对应的索引，没有就现建。
    pub fn open(&mut self, slots: &Slots, list: &RackList) -> Option<u32> {
        if let Some(&id) = self.by_list.get(list) {
            return Some(id);
        }
        if list.is_empty() {
            return None;
        }
        let base = bases(list)?;
        let all = list.iter().flat_map(|&p| disks(slots, p));
        let index = Index::build(all.map(|(id, d)| (id, d, Access::Full)));
        let list = list.clone();
        self.next += 1;
        self.attach(self.next, View { list, base, index });
        Some(self.next)
    }

    fn attach(&mut self, id: u32, view: View) {
        for &p in view.list.iter() {
            self.by_rack.entry(p).or_default().push(id);
        }
        self.by_list.insert(view.list.clone(), id);
        self.views.insert(id, view);
    }

    fn detach(&mut self, id: u32) -> Option<View> {
        let view = self.views.remove(&id)?;
        self.by_list.remove(&view.list);
        for p in view.list.iter() {
            if let Some(v) = self.by_rack.get_mut(p) {
                v.retain(|&x| x != id);
                if v.is_empty() {
                    self.by_rack.remove(p);
                }
            }
        }
        Some(view)
    }

    /// 盘位里放进或拿走了一张盘。
    pub fn track(&mut self, rack: BlockPos, slot: usize, disk: &Disk, on: bool) {
        for id in self.by_rack.get(&rack).into_iter().flatten() {
            if let Some(view) = self.views.get_mut(id) {
                let store = Racks::store_id(rack, slot);
                if on {
                    view.index.add(store, disk, Access::Full);
                } else {
                    view.index.remove(store, disk, Access::Full);
                }
            }
        }
    }

    pub fn retarget<'a>(&mut self, slots: &Slots, current: impl Iterator<Item = &'a RackList>) {
        if self.views.is_empty() {
            return;
        }
        let current: BTreeSet<&RackList> = current.collect();
        let stale: Vec<u32> = self
            .by_list
            .iter()
            .filter(|(list, _)| !current.contains(list))
            .map(|(_, &id)| id)
            .collect();
        self.idle.retain(|id| stale.contains(id));
        if stale.is_empty() {
            return;
        }
        // 还没有索引的名单，按盘架查。一个盘架可能属于几份名单。
        let mut wanted: BTreeMap<BlockPos, Vec<&RackList>> = BTreeMap::new();
        for list in current {
            if !self.by_list.contains_key(list) {
                for &p in list.iter() {
                    wanted.entry(p).or_default().push(list);
                }
            }
        }
        for id in stale {
            let Some(view) = self.views.get(&id) else {
                continue;
            };
            let mut shared: BTreeMap<&RackList, usize> = BTreeMap::new();
            for list in view.list.iter().filter_map(|p| wanted.get(p)).flatten() {
                *shared.entry(list).or_default() += 1;
            }
            let best = shared
                .into_iter()
                .filter(|(list, _)| !self.by_list.contains_key(*list))
                .max_by_key(|&(_, n)| n)
                // 差得多时原索引留着备用，用到新名单再另建。
                .filter(|(list, n)| 4 * (view.list.len() + list.len() - 2 * n) <= *n);
            match best {
                Some((list, _)) => {
                    self.idle.retain(|&x| x != id);
                    let moved = self.detach(id).and_then(|v| v.shift(slots, list));
                    if let Some(view) = moved {
                        self.attach(id, view);
                    }
                }
                None if !self.idle.contains(&id) => self.idle.push_back(id),
                None => {}
            }
        }
        while self.idle.len() > IDLE_KEPT {
            if let Some(old) = self.idle.pop_front() {
                self.detach(old);
            }
        }
    }
}

impl View {
    fn shift(mut self, slots: &Slots, to: &RackList) -> Option<View> {
        let base = bases(to)?;
        for (store, &p) in &self.base {
            if base.get(store) != Some(&p) {
                for (id, d) in disks(slots, p) {
                    self.index.remove(id, d, Access::Full);
                }
            }
        }
        for (store, &p) in &base {
            if self.base.get(store) != Some(&p) {
                for (id, d) in disks(slots, p) {
                    self.index.add(id, d, Access::Full);
                }
            }
        }
        self.list = to.clone();
        self.base = base;
        Some(self)
    }
}

/// 一张网络的在线盘架合并成的库存，内容就地修改。
pub struct NetStock<'a> {
    pub(crate) racks: &'a mut Racks,
    pub(crate) view: u32,
}

impl NetStock<'_> {
    fn view(&self) -> &View {
        &self.racks.nets.views[&self.view]
    }

    /// 就地改一张盘里的一种资源，并同步到登记了这张盘的全部索引。
    fn change(&mut self, id: StoreId, key: Key, f: impl FnOnce(&mut Store) -> u64) -> u64 {
        let slot = (id % SLOTS as u64) as usize;
        let rack = self.view().base[&(id - slot as u64)];
        let Racks { racks, nets } = &mut *self.racks;
        let disk = racks.get_mut(&rack).and_then(|s| s[slot].as_mut());
        let disk = disk.expect("索引只指向现有的盘");
        let before = Mark::of(disk, key);
        let n = f(disk);
        for v in nets.by_rack.get(&rack).into_iter().flatten() {
            if let Some(view) = nets.views.get_mut(v) {
                view.index.moved(id, disk, key, before);
            }
        }
        n
    }
}

impl Stock for NetStock<'_> {
    fn total(&self, medium: Medium, key: Key) -> u64 {
        self.view().index.total(medium, key)
    }

    fn listing(&self, medium: Medium) -> BTreeMap<Key, u64> {
        self.view().index.listing(medium)
    }

    fn insert(&mut self, medium: Medium, key: Key, n: u64) -> Deposit {
        let mut left = n;
        while left > 0 {
            let Some(id) = self.view().index.next_deposit(medium, key) else {
                break;
            };
            left -= self.change(id, key, |d| d.insert(key, left).taken);
        }
        let reason = (left > 0).then(|| {
            let racks = self.view().base.values();
            let all = racks.flat_map(|&p| disks(&self.racks.racks, p));
            refusal(all.map(|(_, d)| (true, d)), medium, key)
        });
        Deposit {
            stored: n - left,
            rest: left,
            reason,
        }
    }

    fn extract(&mut self, medium: Medium, key: Key, n: u64) -> u64 {
        let mut got = 0;
        while got < n {
            let Some(id) = self.view().index.next_withdraw(medium, key) else {
                break;
            };
            got += self.change(id, key, |d| d.extract(key, n - got));
        }
        got
    }

    fn available(&self) -> BTreeMap<(Medium, Key), u64> {
        self.view().index.available()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_few_disconnected_networks_keep_their_index() {
        let mut racks = Racks::new();
        let list = |x: i32| -> RackList { [BlockPos::new(x, 0, 0)].into() };
        for x in 0..20 {
            let mut d = Store::disk(Medium::Item, 1).unwrap();
            d.insert(1, 5);
            racks.insert(BlockPos::new(x, 0, 0), 0, d).unwrap();
            assert!(racks.net(&list(x)).is_some());
            racks.retarget([list(x)].iter());
        }
        assert_eq!(racks.nets.views.len(), IDLE_KEPT + 1);
        assert_eq!(racks.nets.by_rack.len(), IDLE_KEPT + 1);
        // 断开期间盘有变化，接回后沿用的索引仍然正确。
        racks.eject(BlockPos::new(17, 0, 0), 0);
        let before = racks.nets.next;
        racks.retarget([list(17)].iter());
        assert_eq!(racks.net(&list(17)).unwrap().total(Medium::Item, 1), 0);
        assert_eq!(racks.nets.next, before, "没有重建");
    }
}
