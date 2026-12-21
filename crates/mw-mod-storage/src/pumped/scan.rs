//! 只读扫描：控制器周围的机组与头顶的上水库。

use mw_gridstore::power_pumped_storage::unit_for_id;
use mw_gridstore::Unit;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const MAX_UNITS: usize = 16;
const MAX_RISE: i32 = 64;
const MAX_WATER: usize = 4096;
const SIDES: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];
const UNIT_NAMES: [&str; 4] = [
    "base:pump_unit_t2",
    "base:turbine_unit_t2",
    "base:pump_unit_large_t4",
    "base:turbine_unit_large_t4",
];

/// 方块表里认得的方块。
pub(super) struct Blocks {
    pub controller: Option<BlockId>,
    water: Option<BlockId>,
    units: BTreeMap<BlockId, Unit>,
}

impl Blocks {
    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        Self {
            controller: blocks.lookup("base:pumped_station_controller_t2"),
            water: blocks.lookup("base:water"),
            units: UNIT_NAMES
                .iter()
                .filter_map(|n| Some((blocks.lookup(n)?, unit_for_id(n)?)))
                .collect(),
        }
    }

    /// 这个方块的增删会不会改变某座站的形状。
    pub fn matters(&self, b: BlockId) -> bool {
        Some(b) == self.controller || Some(b) == self.water || self.units.contains_key(&b)
    }

    /// 与控制器连成一片的机组，已被别的站占用的不算。
    pub fn units(
        &self,
        world: &World,
        ctl: BlockPos,
        claimed: &mut BTreeSet<BlockPos>,
    ) -> Vec<(BlockPos, Unit)> {
        let mut found = Vec::new();
        let mut queue = VecDeque::from([ctl]);
        while let Some(at) = queue.pop_front() {
            for side in SIDES {
                let p = at.offset(side);
                let unit = world.block(p).and_then(|b| self.units.get(&b));
                if let Some(&unit) = unit {
                    if found.len() < MAX_UNITS && claimed.insert(p) {
                        found.push((p, unit));
                        queue.push_back(p);
                    }
                }
            }
        }
        found
    }

    /// 上水库的（水量，水头）。没有水、碰到未加载区块或与别的站共用时为 `None`。
    pub fn reservoir(
        &self,
        world: &World,
        ctl: BlockPos,
        claimed: &mut BTreeSet<BlockPos>,
    ) -> Option<(u64, u32)> {
        let water = self.water?;
        let mut start = None;
        for dy in 1..=MAX_RISE {
            let p = ctl.offset([0, dy, 0]);
            if world.block(p)? == water {
                start = Some(p);
                break;
            }
        }
        let start = start?;
        if claimed.contains(&start) {
            return None;
        }
        let mut seen = BTreeSet::from([start]);
        let mut queue = VecDeque::from([start]);
        while let Some(at) = queue.pop_front() {
            for side in SIDES {
                let p = at.offset(side);
                if p.y < start.y || seen.len() >= MAX_WATER || seen.contains(&p) {
                    continue;
                }
                if world.block(p)? == water {
                    seen.insert(p);
                    queue.push_back(p);
                }
            }
        }
        let mut tops: BTreeMap<(i32, i32), i32> = BTreeMap::new();
        for p in &seen {
            let top = tops.entry((p.x, p.z)).or_insert(p.y);
            *top = (*top).max(p.y);
        }
        let sum: i64 = tops.values().map(|&y| i64::from(y - ctl.y)).sum();
        let head = u32::try_from(sum / tops.len() as i64).ok()?;
        let count = seen.len() as u64;
        claimed.extend(seen);
        Some((count, head))
    }
}
