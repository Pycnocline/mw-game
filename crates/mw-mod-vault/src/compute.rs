//! 库网订单的算力排队：把分区事实换成 `mw-zone` 的分区，按游戏时间发放开工许可。
//!
//! 一张订单开工前花掉固定份数并占一个调度位，做完归还。队列不进存档：读档后订单重新排队，
//! 只损失几刻。

use std::collections::{BTreeMap, BTreeSet};

use mw_vault::compute::{capacity, CRAFT_COST, GATE_UNITS};
use mw_vault_site::Site;
use mw_world::BlockPos;
use mw_zone::{Boundary, Priority, Request, Scheduler, ZoneId};

/// 订单排队与开工许可。
#[derive(Default)]
pub struct Compute {
    sched: Scheduler,
    /// 分区代表格到编号。
    zones: BTreeMap<BlockPos, ZoneId>,
    next: u32,
    /// 上次同步分区时的摆放版本。
    revision: Option<u64>,
    now_ms: u64,
    /// 正在排队或已开工的订单及所在分区。
    keys: BTreeMap<u64, ZoneId>,
    granted: BTreeSet<u64>,
}

impl Compute {
    /// 这张订单能不能做。
    pub fn granted(&self, key: u64) -> bool {
        self.granted.contains(&key)
    }

    /// 推进 `dt_ms`。`wanted` 是还需要算力的订单和它下单的终端；不在里面的视为做完，归还调度位。
    pub fn update(&mut self, site: &Site, dt_ms: u64, wanted: &[(u64, BlockPos)]) {
        // 先建新分区，请求跟着终端挪过去，最后才删旧分区。
        let stale = (self.revision != Some(site.revision())).then(|| self.sync_zones(site));
        let keep: BTreeSet<u64> = wanted.iter().map(|w| w.0).collect();
        let gone: Vec<u64> = self.keys.keys().copied().collect();
        for key in gone.into_iter().filter(|k| !keep.contains(k)) {
            self.forget(key);
        }
        for &(key, term) in wanted {
            let zone = site
                .zone_key(term)
                .and_then(|c| self.zones.get(&c).copied());
            match (zone, self.keys.get(&key).copied()) {
                // 终端断网：归还位子，接回来后重新排队。
                (None, Some(_)) => self.forget(key),
                (Some(z), None) => {
                    let request = Request {
                        key,
                        cost: CRAFT_COST,
                        class: Priority::Normal,
                        slot: true,
                    };
                    if self.sched.submit(z, request) {
                        self.keys.insert(key, z);
                    }
                }
                (Some(z), Some(old)) if z != old && self.sched.retarget(key, z) => {
                    self.keys.insert(key, z);
                }
                _ => {}
            }
        }
        for id in stale.into_iter().flatten() {
            let lost: Vec<u64> = self
                .keys
                .iter()
                .filter(|(_, &z)| z == id)
                .map(|(&k, _)| k)
                .collect();
            // 终端暂时没有分区的订单重新排队。
            lost.into_iter().for_each(|k| self.forget(k));
            self.sched.remove_zone(id);
        }
        self.now_ms += dt_ms;
        let mut done = Vec::new();
        self.sched.advance(self.now_ms, &mut done);
        self.granted.extend(done.iter().map(|d| d.key));
    }

    fn forget(&mut self, key: u64) {
        self.sched.cancel(key);
        self.keys.remove(&key);
        self.granted.remove(&key);
    }

    /// 按现在的摆放建分区，返回已经不存在的旧编号。
    fn sync_zones(&mut self, site: &Site) -> Vec<ZoneId> {
        let mut zones = BTreeMap::new();
        for f in site.zones() {
            let id = self.zones.get(&f.key).copied().unwrap_or_else(|| {
                self.next += 1;
                ZoneId(self.next)
            });
            self.sched.set_zone(id, capacity(f.supply));
            zones.insert(f.key, id);
        }
        let ports = site.boundaries().into_iter().filter_map(|(a, b)| {
            Some(Boundary {
                a: *zones.get(&a)?,
                b: *zones.get(&b)?,
                units: GATE_UNITS,
                open: true,
            })
        });
        self.sched.set_boundaries(ports.collect());
        let live: BTreeSet<ZoneId> = zones.values().copied().collect();
        self.revision = Some(site.revision());
        let old = std::mem::replace(&mut self.zones, zones);
        old.into_values().filter(|id| !live.contains(id)).collect()
    }
}

#[cfg(test)]
mod tests {
    use mw_vault::channels::{DeviceKind, LineKind};
    use mw_vault_site::Role;

    use super::*;

    fn at(x: i32) -> BlockPos {
        BlockPos::new(x, 0, 0)
    }

    /// 一台终端、一段线缆、一块控制核。
    fn site() -> Site {
        let mut s = Site::default();
        s.set_role(at(0), Some(Role::Device(DeviceKind::Terminal)));
        s.set_role(at(1), Some(Role::Line(LineKind::Light, 0)));
        s.set_role(at(2), Some(Role::Core));
        s
    }

    fn orders(n: u64) -> Vec<(u64, BlockPos)> {
        (1..=n).map(|k| (k, at(0))).collect()
    }

    fn running(c: &Compute, n: u64) -> usize {
        (1..=n).filter(|&k| c.granted(k)).count()
    }

    #[test]
    fn extra_orders_wait_for_a_slot_and_processors_add_slots() {
        let mut s = site();
        let mut c = Compute::default();
        c.update(&s, 1000, &orders(5));
        assert_eq!(running(&c, 5), 2);
        // 做完一张，排队的接上。
        let rest: Vec<_> = orders(5).into_iter().filter(|o| o.0 != 1).collect();
        c.update(&s, 1000, &rest);
        assert_eq!(running(&c, 5), 2);
        s.set_role(BlockPos::new(2, 1, 0), Some(Role::Processor(2)));
        c.update(&s, 1000, &rest);
        assert_eq!(running(&c, 5), 4);
    }

    #[test]
    fn a_gate_borrows_from_the_neighbor_until_its_face_is_cut() {
        let mut s = Site::default();
        s.set_role(at(0), Some(Role::Device(DeviceKind::Terminal)));
        s.set_role(at(1), Some(Role::Line(LineKind::Light, 0)));
        s.set_role(at(2), Some(Role::Device(DeviceKind::Gate)));
        s.set_role(at(3), Some(Role::Line(LineKind::Light, 0)));
        s.set_role(at(4), Some(Role::Core));
        assert_eq!(s.boundaries(), [(at(1), at(3))]);
        // 本区没有控制核，每刻只有 4 份；两张单共 24 份，借到邻区的算力会快一些。
        let ticks = |s: &Site| {
            let mut c = Compute::default();
            (1..=20).find(|_| {
                c.update(s, 50, &orders(2));
                running(&c, 2) == 2
            })
        };
        let joined = ticks(&s);
        s.toggle_cut(at(3), mw_world::Face::NegX);
        assert!(s.boundaries().is_empty());
        assert!(joined < ticks(&s), "断开后借不到，做得更慢");
    }

    #[test]
    fn a_new_zone_key_keeps_running_orders() {
        let mut s = site();
        let mut c = Compute::default();
        c.update(&s, 1000, &orders(2));
        assert_eq!(running(&c, 2), 2);
        // 在更小的坐标接一段线缆，分区的代表格随之改变。
        s.set_role(
            BlockPos::new(1, -1, 0),
            Some(Role::Line(LineKind::Light, 0)),
        );
        c.update(&s, 50, &orders(2));
        assert_eq!(running(&c, 2), 2);
        // 终端断网的订单重新排队。
        s.set_role(at(1), None);
        c.update(&s, 50, &orders(2));
        assert_eq!(running(&c, 2), 0);
    }
}
