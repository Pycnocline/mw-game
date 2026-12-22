//! 由摆放算出的通道结果和每个终端能用的盘架。只在库网方块变化后重算一次。

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use mw_vault::channels::{Allocation, DeviceKind, Layout, NetUsage, Verdict};
use mw_vault::{Cell, DeviceId};
use mw_world::BlockPos;

use crate::role::Role;

/// 一张网络里在线的盘架，按位置升序。同一份名单由多个终端共用。
pub type RackList = Arc<[BlockPos]>;

#[derive(Clone, Debug, Default)]
pub(crate) struct Topology {
    pub verdicts: BTreeMap<BlockPos, Verdict>,
    /// 在线终端能用的盘架。没有盘架的终端不列。
    pub nets: BTreeMap<BlockPos, RackList>,
    /// 每个导电格所属网络的序号。
    pub labels: BTreeMap<Cell, usize>,
    /// 按网络序号排列的通道账。
    pub usage: Vec<NetUsage>,
}

impl Topology {
    pub fn compute(
        placed: &BTreeMap<BlockPos, Role>,
        ids: &BTreeMap<BlockPos, DeviceId>,
        layout: &Layout,
    ) -> Self {
        let by_id: BTreeMap<DeviceId, BlockPos> = ids.iter().map(|(&p, &id)| (id, p)).collect();
        let Allocation {
            verdicts: allocated,
            labels,
            nets: usage,
        } = layout.allocate_nets();
        let verdicts: BTreeMap<BlockPos, Verdict> = allocated
            .into_iter()
            .filter_map(|(id, v)| by_id.get(&id).map(|&p| (p, v)))
            .collect();
        let touching = |p: BlockPos| -> BTreeSet<usize> {
            layout
                .around([p.x, p.y, p.z])
                .filter_map(|n| labels.get(&n))
                .copied()
                .collect()
        };
        let online = |kinds: &'static [DeviceKind]| {
            placed
                .iter()
                .filter(move |(_, &role)| matches!(role, Role::Device(k) if kinds.contains(&k)))
                .map(|(&p, _)| p)
                .filter(|p| verdicts.get(p).is_some_and(Verdict::online))
        };
        let mut racks: BTreeMap<usize, Vec<BlockPos>> = BTreeMap::new();
        // 巨库控制器在网络里和盘架一样是存储位置。
        for p in online(&[
            DeviceKind::Rack,
            DeviceKind::BulkItem,
            DeviceKind::BulkFluid,
        ]) {
            for l in touching(p) {
                racks.entry(l).or_default().push(p);
            }
        }
        // 设备可以夹在几张网之间，终端看到它挨着的每一张。
        let mut lists: BTreeMap<BTreeSet<usize>, RackList> = BTreeMap::new();
        let mut nets = BTreeMap::new();
        // 终端和接口都要按自己的位置取放网络库存。
        for term in online(&[
            DeviceKind::Terminal,
            DeviceKind::ExtPort,
            DeviceKind::Signal,
        ]) {
            let list = lists.entry(touching(term)).or_insert_with_key(|labels| {
                let all: BTreeSet<BlockPos> = labels
                    .iter()
                    .filter_map(|l| racks.get(l))
                    .flatten()
                    .copied()
                    .collect();
                all.into_iter().collect()
            });
            if !list.is_empty() {
                nets.insert(term, list.clone());
            }
        }
        drop(lists);
        Self {
            verdicts,
            nets,
            labels,
            usage,
        }
    }
}
