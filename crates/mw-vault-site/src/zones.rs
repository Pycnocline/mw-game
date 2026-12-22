//! 分区的事实：每张网由哪一格代表、区内的算力来源一共多少。

use std::collections::{BTreeMap, BTreeSet};

use mw_vault::channels::DeviceKind;
use mw_vault::compute::Supply;
use mw_world::BlockPos;

use crate::role::Role;
use crate::site::Site;

/// 一个分区。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZoneFacts {
    /// 区内位置最小的导电格。摆放没变时稳定。
    pub key: BlockPos,
    /// 区内全部算力来源之和。
    pub supply: Supply,
}

impl Site {
    /// 全部分区，按网络序号。
    pub fn zones(&self) -> Vec<ZoneFacts> {
        let mut found: BTreeMap<usize, ZoneFacts> = BTreeMap::new();
        for (&[x, y, z], &label) in self.labels() {
            let key = BlockPos::new(x, y, z);
            let zone = found.entry(label).or_insert(ZoneFacts {
                key,
                supply: Supply::default(),
            });
            zone.key = zone.key.min(key);
        }
        for (pos, role) in self.placed() {
            let Some(supply) = role.supply() else {
                continue;
            };
            // 控制核导电，自己就在网里；其他来源要贴着控制核，贴几块也只算一次。
            let cell = match role {
                Role::Core => Some(pos),
                _ => mw_world::Face::ALL
                    .iter()
                    .map(|&f| pos.neighbor(f))
                    .find(|&n| self.role_at(n) == Some(Role::Core)),
            };
            let label = cell.and_then(|c| self.labels().get(&[c.x, c.y, c.z]));
            if let Some(zone) = label.and_then(|l| found.get_mut(l)) {
                zone.supply = zone.supply.plus(supply);
            }
        }
        // 外部来源（机柜）：任一格贴着控制核就归到那张网，同一组只算一次。
        let mut counted = BTreeSet::new();
        for (&pos, &(group, supply)) in &self.sources {
            let label = mw_world::Face::ALL
                .iter()
                .map(|&f| pos.neighbor(f))
                .filter(|&n| self.role_at(n) == Some(Role::Core))
                .find_map(|c| self.labels().get(&[c.x, c.y, c.z]));
            if let Some(zone) = label.and_then(|l| found.get_mut(l)) {
                if counted.insert(group) {
                    zone.supply = zone.supply.plus(supply);
                }
            }
        }
        found.into_values().collect()
    }

    /// 隔离口连着的分区对，用代表格表示。隔离口挨着几张网就两两相邻；扳手断开朝它的那一面即断开。
    pub fn boundaries(&self) -> Vec<(BlockPos, BlockPos)> {
        let gates: Vec<BlockPos> = self
            .placed()
            .filter(|&(_, r)| r == Role::Device(DeviceKind::Gate))
            .map(|(p, _)| p)
            .collect();
        if gates.is_empty() {
            return Vec::new();
        }
        let mut keys: BTreeMap<usize, BlockPos> = BTreeMap::new();
        for (&[x, y, z], &label) in self.labels() {
            let cell = BlockPos::new(x, y, z);
            let key = keys.entry(label).or_insert(cell);
            *key = (*key).min(cell);
        }
        let layout = self.layout();
        let mut out = Vec::new();
        for p in gates {
            let touched: BTreeSet<usize> = layout
                .around([p.x, p.y, p.z])
                .filter_map(|n| self.labels().get(&n).copied())
                .collect();
            for (i, a) in touched.iter().enumerate() {
                for b in touched.iter().skip(i + 1) {
                    out.push((keys[a], keys[b]));
                }
            }
        }
        out
    }

    /// `pos` 归属分区的代表格。线缆和控制核看自己那张网，设备看它挨着的那张。
    pub fn zone_key(&self, pos: BlockPos) -> Option<BlockPos> {
        let label = self.label_at(pos)?;
        self.labels()
            .iter()
            .filter(|(_, &l)| l == label)
            .map(|(&[x, y, z], _)| BlockPos::new(x, y, z))
            .min()
    }
}
