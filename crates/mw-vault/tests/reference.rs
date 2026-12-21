//! 随机存取序列下，带索引的库存与逐盘扫描的参照实现每一步的返回值和内容都相同。

use std::cmp::Reverse;
use std::collections::BTreeMap;

use mw_vault::media::{Limits, Medium, Refusal, Store};
use mw_vault::vault::{PortAccess, Vault};

type Ports = Option<BTreeMap<u32, bool>>;

/// 不建索引，每次都看全部存储位置。
#[derive(Default)]
struct Plain(BTreeMap<u64, (Store, Ports)>);

fn visible(p: &Ports) -> bool {
    p.as_ref().is_none_or(|p| !p.is_empty())
}

fn writable(p: &Ports) -> bool {
    p.as_ref()
        .is_none_or(|p| p.values().any(|read_only| !read_only))
}

impl Plain {
    fn listing(&self, medium: Medium) -> BTreeMap<u32, u64> {
        let mut out = BTreeMap::new();
        for (s, p) in self.0.values() {
            if visible(p) && s.medium == medium {
                for (k, n) in s.contents() {
                    *out.entry(k).or_insert(0) += n;
                }
            }
        }
        out
    }

    fn available(&self) -> BTreeMap<(Medium, u32), u64> {
        let mut out = BTreeMap::new();
        for (s, p) in self.0.values() {
            if writable(p) && !s.read_only {
                for (k, n) in s.contents() {
                    *out.entry((s.medium, k)).or_insert(0) += n;
                }
            }
        }
        out
    }

    fn insert(&mut self, medium: Medium, key: u32, n: u64) -> (u64, Option<Refusal>) {
        let mut order: Vec<_> = self
            .0
            .iter()
            .filter(|(_, (s, p))| writable(p) && s.medium == medium)
            .map(|(&id, (s, _))| (Reverse(s.priority), s.count(key) == 0, id))
            .collect();
        order.sort();
        let mut left = n;
        for (_, _, id) in order {
            left -= self.0.get_mut(&id).unwrap().0.insert(key, left).taken;
        }
        (n - left, (left > 0).then(|| self.why_not(medium, key)))
    }

    fn why_not(&self, medium: Medium, key: u32) -> Refusal {
        let mut found = Refusal::NotAllowed;
        for (s, p) in self.0.values() {
            if !visible(p) || s.medium != medium {
                continue;
            }
            if !writable(p) {
                found = Refusal::ReadOnly;
            } else if let Some(r) = s.room_for(key, 1).reason {
                if r != Refusal::NotAllowed {
                    return r;
                }
            }
        }
        found
    }

    fn extract(&mut self, medium: Medium, key: u32, n: u64) -> u64 {
        let mut order: Vec<_> = self
            .0
            .iter()
            .filter(|(_, (s, p))| writable(p) && s.medium == medium)
            .map(|(&id, (s, _))| (s.priority, id))
            .collect();
        order.sort();
        let mut got = 0;
        for (_, id) in order {
            got += self.0.get_mut(&id).unwrap().0.extract(key, n - got);
        }
        got
    }
}

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.0 >> 32) % n
    }

    fn medium(&mut self) -> Medium {
        [Medium::Item, Medium::Item, Medium::Fluid][self.below(3) as usize]
    }

    fn store(&mut self) -> Store {
        let limits = Limits {
            kinds: self.below(6) as u32,
            total: self.below(80),
        };
        let mut s = Store::new(self.medium(), limits).with_priority(self.below(4) as i8 - 2);
        for _ in 0..self.below(5) {
            s.insert(self.below(10) as u32, self.below(30));
        }
        // 白名单和只读可以在已有内容之后才设上。
        if self.below(4) == 0 {
            let keys: Vec<u32> = (0..self.below(5)).map(|_| self.below(10) as u32).collect();
            s = s.with_whitelist(keys);
        }
        s.read_only = self.below(8) == 0;
        s
    }
}

fn contents(s: &Store) -> Vec<(u32, u64)> {
    assert_eq!(s.used(), s.contents().map(|c| c.1).sum::<u64>());
    s.contents().collect()
}

#[test]
fn every_step_matches_a_scan_of_all_stores() {
    let mut split = 0;
    for seed in 0..300 {
        let mut rng = Rng(seed);
        let (mut v, mut w) = (Vault::new(), Plain::default());
        for step in 0..250 {
            let (id, medium, key) = (rng.below(12), rng.medium(), rng.below(10) as u32);
            match rng.below(16) {
                0 => {
                    let s = rng.store();
                    let new = !w.0.contains_key(&id);
                    assert_eq!(v.add_disk(id, s.clone()), new);
                    w.0.entry(id).or_insert((s, None));
                }
                1 => {
                    let is_disk = w.0.get(&id).is_some_and(|s| s.1.is_none());
                    let gone = is_disk.then(|| w.0.remove(&id).unwrap().0);
                    let took = v.remove_disk(id);
                    assert_eq!(took.as_ref().map(contents), gone.as_ref().map(contents));
                }
                2 => {
                    let (port, read_only, s) =
                        (rng.below(3) as u32, rng.below(2) == 0, rng.store());
                    v.attach(id, port, PortAccess { read_only }, || s.clone());
                    let slot = w.0.entry(id).or_insert((s, Some(BTreeMap::new())));
                    if let Some(p) = slot.1.as_mut() {
                        p.insert(port, read_only);
                    }
                }
                3 => {
                    let port = rng.below(3) as u32;
                    v.detach(id, port);
                    if let Some(p) = w.0.get_mut(&id).and_then(|s| s.1.as_mut()) {
                        p.remove(&port);
                    }
                }
                4 => {
                    // 绕过库网直接改内容和设置。
                    let (n, priority) = (rng.below(40), rng.below(3) as i8);
                    let (total, lock) = (rng.below(80), rng.below(4) == 0);
                    let edit = |s: &mut Store| {
                        s.insert(key, n);
                        s.extract((key + 1) % 10, n);
                        s.priority = priority;
                        s.limits.total = total;
                        s.read_only = lock;
                    };
                    let is_disk = w.0.get(&id).map(|s| s.1.is_none());
                    assert_eq!(v.store_mut(id).is_some(), is_disk == Some(true));
                    assert_eq!(v.container_mut(id).is_some(), is_disk == Some(false));
                    if let Some(mut s) = match is_disk {
                        Some(true) => v.store_mut(id),
                        _ => v.container_mut(id),
                    } {
                        edit(&mut s);
                    }
                    if let Some(s) = w.0.get_mut(&id) {
                        edit(&mut s.0);
                    }
                }
                5..=10 => {
                    let n = rng.below(120);
                    let d = v.insert(medium, key, n);
                    assert_eq!(
                        (d.stored, d.reason),
                        w.insert(medium, key, n),
                        "{seed} {step}"
                    );
                    assert_eq!(d.rest, n - d.stored);
                    split += u32::from(d.stored > 80);
                }
                _ => {
                    let n = rng.below(90);
                    assert_eq!(v.extract(medium, key, n), w.extract(medium, key, n));
                }
            }
            for (id, (s, _)) in &w.0 {
                assert_eq!(
                    contents(v.store(*id).unwrap()),
                    contents(s),
                    "{seed} {step}"
                );
            }
            for m in [Medium::Item, Medium::Fluid] {
                let all = w.listing(m);
                assert_eq!(v.total(m, key), all.get(&key).copied().unwrap_or(0));
                assert_eq!(v.listing(m), all);
            }
            assert_eq!(v.available(), w.available());
        }
    }
    assert!(split > 20, "跨盘存入的样本太少：{split}");
}
