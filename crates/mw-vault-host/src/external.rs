//! 外接口（`vault_port_ext`）：紧挨着它的箱子并进同一张网络的终端。
//!
//! 东西仍放在箱子里，库网不留副本，所以不会多也不会少。终端看到的是盘与箱子的合计；
//! 取出先从盘里拿，不够的从箱子拿；存入先进盘，装不下的进箱子。只认不带耐久和附加数据
//! 的物品。订单、常备库存、导出口和工程单位仍只看盘。

use crate::ports::{plain, SIDES};
use crate::VaultNet;
use mw_items::{ItemId, ItemRegistry, ItemStack};
use mw_mod_containers::hopper::{port, room, HopperWorld, Port};
use mw_vault::access::Perm;
use mw_vault::media::Medium;
use mw_vault::terminal::{Entry, Terminal};
use mw_vault::vault::{Deposit, Stock};
use mw_vault::Key;
use mw_world::BlockPos;
use std::collections::BTreeMap;

const EXTERNAL: &str = "base:vault_port_ext";

/// 网络库存加上外接箱子里的数量，只用来列清单。
struct Merged<'a, S> {
    inner: S,
    extra: &'a BTreeMap<Key, u64>,
}

impl<S: Stock> Stock for Merged<'_, S> {
    fn total(&self, medium: Medium, key: Key) -> u64 {
        let extra = match medium {
            Medium::Item => self.extra.get(&key).copied().unwrap_or(0),
            Medium::Fluid => 0,
        };
        self.inner.total(medium, key).saturating_add(extra)
    }

    fn listing(&self, medium: Medium) -> BTreeMap<Key, u64> {
        let mut out = self.inner.listing(medium);
        if medium == Medium::Item {
            for (&key, &n) in self.extra {
                let have = out.entry(key).or_insert(0);
                *have = have.saturating_add(n);
            }
        }
        out
    }

    fn insert(&mut self, medium: Medium, key: Key, n: u64) -> Deposit {
        self.inner.insert(medium, key, n)
    }

    fn extract(&mut self, medium: Medium, key: Key, n: u64) -> u64 {
        self.inner.extract(medium, key, n)
    }

    fn available(&self) -> BTreeMap<(Medium, Key), u64> {
        self.inner.available()
    }
}

impl VaultNet {
    /// 和终端 `term` 同网、在线的外接口紧挨着的箱子，按坐标排序、不重复。
    pub fn external_boxes(&mut self, term: BlockPos, world: &mut dyn HopperWorld) -> Vec<[i32; 3]> {
        let mut out = std::collections::BTreeSet::new();
        for pos in self.port_positions() {
            let here = [pos.x, pos.y, pos.z];
            if world.block_name(here) != Some(EXTERNAL) || !self.serves(term, pos) {
                continue;
            }
            for side in SIDES {
                let near = [here[0] + side[0], here[1] + side[1], here[2] + side[2]];
                let store = world.block_name(near).and_then(port) == Some(Port::Store);
                if store && world.allows(here, near) && world.slots(near).is_some() {
                    out.insert(near);
                }
            }
        }
        out.into_iter().collect()
    }

    fn serves(&self, term: BlockPos, port: BlockPos) -> bool {
        let site = self.site();
        site.online(term)
            && site.online(port)
            && site
                .net_of(term)
                .is_some_and(|n| Some(n) == site.net_of(port))
    }

    /// 同 [`VaultNet::entries`]，数量里并上外接箱子的 `extra`。
    pub fn entries_with(
        &mut self,
        term: BlockPos,
        view: &Terminal,
        name: &dyn Fn(Medium, Key) -> String,
        extra: &BTreeMap<Key, u64>,
    ) -> Option<Vec<Entry>> {
        let inner = self.stock(term)?;
        let stock = Merged { inner, extra };
        Some(view.entries(&stock, Perm::ALL, name, &|_, _| false))
    }

    /// 盘里现在有多少件 `key`。
    pub fn disk_total(&mut self, term: BlockPos, key: Key) -> u64 {
        self.stock(term).map_or(0, |s| s.total(Medium::Item, key))
    }

    /// `n` 件里盘还装得下多少。试着存进去再原样取回，状态不变。
    pub fn disk_room(&mut self, term: BlockPos, key: Key, n: u64) -> u64 {
        let Some(mut stock) = self.stock(term) else {
            return 0;
        };
        let stored = stock.insert(Medium::Item, key, n).stored;
        stock.extract(Medium::Item, key, stored);
        stored
    }
}

/// `boxes` 里可并进网络的物品合计。
pub fn box_stock(
    world: &mut dyn HopperWorld,
    boxes: &[[i32; 3]],
    items: &ItemRegistry,
) -> BTreeMap<Key, u64> {
    let mut out = BTreeMap::new();
    for &at in boxes {
        let slots = world.slots(at).unwrap_or_default();
        for s in slots.iter().flatten().filter(|s| plain(s, items)) {
            *out.entry(s.item.0).or_insert(0) += u64::from(s.count);
        }
    }
    out
}

/// 从 `boxes` 取走至多 `n` 件，返回取到的件数。
pub fn box_take(
    world: &mut dyn HopperWorld,
    boxes: &[[i32; 3]],
    key: Key,
    n: u64,
    items: &ItemRegistry,
) -> u64 {
    let mut left = n;
    for &at in boxes {
        let Some(mut slots) = world.slots(at) else {
            continue;
        };
        let before = left;
        for slot in slots.iter_mut().rev() {
            let Some(s) = slot.filter(|s| s.item.0 == key && plain(s, items)) else {
                continue;
            };
            let got = u64::from(s.count).min(left) as u32;
            left -= u64::from(got);
            *slot = (s.count > got).then(|| s.with_count(s.count - got));
        }
        if left != before {
            world.set_slots(at, slots);
        }
    }
    n - left
}

/// 往 `boxes` 放至多 `n` 件，返回放进去的件数。不能按种类记数的物品不放。
pub fn box_put(
    world: &mut dyn HopperWorld,
    boxes: &[[i32; 3]],
    key: Key,
    n: u64,
    items: &ItemRegistry,
) -> u64 {
    let one = ItemStack::new(ItemId(key), 1);
    if !plain(&one, items) {
        return 0;
    }
    let mut left = n;
    for &at in boxes {
        let Some(mut slots) = world.slots(at) else {
            continue;
        };
        let before = left;
        while left > 0 {
            let Some(j) = room(&slots, Port::Store, false, &one, items) else {
                break;
            };
            slots[j] = Some(one.with_count(slots[j].map_or(0, |s| s.count) + 1));
            left -= 1;
        }
        if left != before {
            world.set_slots(at, slots);
        }
    }
    n - left
}
