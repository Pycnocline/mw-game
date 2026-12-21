//! 随机改线、装卸盘和存取下，缓存的名单与就地存取每一步都和从零计算的结果相同。

use std::collections::BTreeSet;

use mw_vault::channels::{DeviceKind, LineKind, Verdict};
use mw_vault::media::{Limits, Medium, Store};
use mw_vault::vault::{Stock, Vault};
use mw_vault_site::{Racks, Role, Site, SLOTS};
use mw_world::BlockPos;

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.0 >> 32) % n
    }

    /// 小空间里摆得密，盘架常常夹在两张网之间。
    fn pos(&mut self) -> BlockPos {
        let mut c = || self.below(4) as i32 - 1;
        BlockPos::new(c(), c(), c())
    }

    fn disk(&mut self) -> Store {
        let medium = [Medium::Item, Medium::Fluid][usize::from(self.below(4) == 0)];
        let limits = Limits {
            kinds: 1 + self.below(4) as u32,
            total: 1 + self.below(60),
        };
        let mut d = Store::new(medium, limits).with_priority(self.below(3) as i8);
        d.insert(self.below(8) as u32, self.below(40));
        d
    }
}

fn around(p: BlockPos) -> [BlockPos; 6] {
    let d = |x, y, z| p.offset([x, y, z]);
    [
        d(-1, 0, 0),
        d(1, 0, 0),
        d(0, -1, 0),
        d(0, 1, 0),
        d(0, 0, -1),
        d(0, 0, 1),
    ]
}

/// 从摆放直接算终端能用的盘架，不用任何缓存。
fn racks_from_scratch(site: &Site, term: BlockPos) -> Vec<BlockPos> {
    let verdicts = site.layout().allocate();
    let online = |p: BlockPos| {
        let id = site.device_id(p);
        id.is_some_and(|id| verdicts.get(&id).is_some_and(Verdict::online))
    };
    let is = |p: BlockPos, kind| site.role_at(p) == Some(Role::Device(kind));
    if !is(term, DeviceKind::Terminal) || !online(term) {
        return Vec::new();
    }
    let conducts = |p: &BlockPos| matches!(site.role_at(*p), Some(Role::Line(..) | Role::Core));
    let mut seen = BTreeSet::new();
    let mut stack = vec![term];
    let mut racks = BTreeSet::new();
    while let Some(c) = stack.pop() {
        for n in around(c) {
            if conducts(&n) && seen.insert(n) {
                stack.push(n);
            }
            if c != term && is(n, DeviceKind::Rack) && online(n) {
                racks.insert(n);
            }
        }
    }
    racks.into_iter().collect()
}

fn copy_of(racks: &Racks, list: &[BlockPos]) -> Vault {
    let mut v = Vault::new();
    for &p in list {
        for slot in 0..SLOTS {
            if let Some(d) = racks.disk(p, slot) {
                v.add_disk(Racks::store_id(p, slot), d.clone());
            }
        }
    }
    v
}

fn contents(d: Option<&Store>) -> Option<Vec<(u32, u64)>> {
    d.map(|d| d.contents().collect())
}

const ROLES: [Role; 10] = [
    Role::Line(LineKind::Light, 0),
    Role::Line(LineKind::Light, 0),
    Role::Line(LineKind::Trunk, 0),
    Role::Line(LineKind::Trunk, 0),
    Role::Core,
    Role::Device(DeviceKind::Rack),
    Role::Device(DeviceKind::Rack),
    Role::Device(DeviceKind::Rack),
    Role::Device(DeviceKind::Terminal),
    Role::Device(DeviceKind::Terminal),
];

#[test]
fn every_step_matches_a_fresh_computation() {
    let (mut moved, mut shared) = (0, 0);
    for seed in 0..40 {
        let mut rng = Rng(seed);
        let (mut site, mut racks) = (Site::default(), Racks::new());
        for _ in 0..40 {
            let role = ROLES[rng.below(10) as usize];
            site.set_role(rng.pos(), Some(role));
        }
        for step in 0..100 {
            let at = rng.pos();
            match rng.below(10) {
                0 => {
                    let role = (rng.below(3) > 0).then(|| ROLES[rng.below(10) as usize]);
                    site.set_role(at, role);
                    if rng.below(2) == 0 {
                        racks.retarget(site.nets());
                    }
                }
                1 | 2 => {
                    let _ = racks.insert(at, rng.below(8) as usize, rng.disk());
                }
                3 => {
                    let _ = racks.insert_first(at, rng.disk());
                }
                4 => {
                    racks.eject(at, rng.below(8) as usize);
                }
                5 if rng.below(3) == 0 => {
                    racks.eject_last(at);
                }
                5 if rng.below(3) == 0 => {
                    racks.take_all(at);
                }
                _ => {}
            }
            let terms: Vec<BlockPos> = site
                .devices()
                .into_iter()
                .map(|d| d.1)
                .filter(|&p| site.role_at(p) == Some(Role::Device(DeviceKind::Terminal)))
                .collect();
            shared += usize::from(site.nets().collect::<BTreeSet<_>>().len() > 1);
            for term in terms {
                let want = racks_from_scratch(&site, term);
                assert_eq!(site.racks_for(term), want, "{seed} {step}");
                let Some(list) = site.net_of(term).cloned() else {
                    assert!(want.is_empty());
                    continue;
                };
                let mut slow = copy_of(&racks, &list);
                let mut fast = racks.net(&list).unwrap();
                let (key, n) = (rng.below(8) as u32, rng.below(90));
                let m = [Medium::Item, Medium::Fluid][usize::from(rng.below(4) == 0)];
                assert_eq!(fast.listing(m), slow.listing(m), "{seed} {step}");
                assert_eq!(fast.total(m, key), slow.total(m, key));
                if rng.below(2) == 0 {
                    assert_eq!(fast.insert(m, key, n), slow.insert(m, key, n));
                } else {
                    let got = fast.extract(m, key, n);
                    assert_eq!(got, slow.extract(m, key, n));
                    moved += got;
                }
                for &p in list.iter() {
                    for slot in 0..SLOTS {
                        let id = Racks::store_id(p, slot);
                        assert_eq!(contents(racks.disk(p, slot)), contents(slow.store(id)));
                    }
                }
            }
        }
    }
    assert!(moved > 1_000 && shared > 100, "样本太少：{moved} {shared}");
}

#[test]
fn unrelated_blocks_keep_the_cache_and_far_apart_racks_never_share_a_store() {
    let mut site = Site::default();
    let at = |x, y, z| BlockPos::new(x, y, z);
    site.set_role(at(0, 0, 0), Some(Role::Line(LineKind::Trunk, 0)));
    let before = site.revision();
    site.set_role(at(0, 0, 0), Some(Role::Line(LineKind::Trunk, 0)));
    site.set_role(at(9, 9, 9), None);
    assert_eq!(site.revision(), before, "没有变化就不重算");
    let mut racks = Racks::new();
    // 这两个位置压缩后得到同一个存储编号。
    let clash = [at(0, 0, 1 << 20), at(0, 1, 0)];
    assert_eq!(Racks::store_id(clash[0], 0), Racks::store_id(clash[1], 0));
    assert!(racks.net(&clash.into()).is_none());
    assert!(racks.net(&[].into()).is_none());
}
