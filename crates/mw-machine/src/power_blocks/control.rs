//! 出力优先级调节器：贴着它的电源、储能按所设优先级出力，贴着它的机器按所设档位分电
//! （1＝保电、2＝普通、3＝后台）。设为 0 或拆掉后，电源回到方块默认，机器回到普通档。
//! 一台设备贴着几个调节器时取数值最小的。

use super::{PowerBlocks, Terminal};
use crate::{Factory, PowerClass};
use mw_world::{BlockId, BlockPos, ChunkPos, World, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};

/// 调节器能设到的最大值。
pub const MAX_PRIORITY_SETTING: u8 = 3;

const SIDES: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

#[derive(Default)]
pub(crate) struct Controls {
    block: Option<BlockId>,
    /// 已放下的调节器。
    placed: BTreeSet<BlockPos>,
    /// 改过设置的调节器。
    set: BTreeMap<BlockPos, u8>,
}

fn around(pos: BlockPos) -> impl Iterator<Item = BlockPos> {
    SIDES.into_iter().map(move |d| pos.offset(d))
}

impl Controls {
    /// 作用在 `device` 上的设置；没有为 `None`。
    pub(super) fn at(&self, device: BlockPos) -> Option<u8> {
        if self.set.is_empty() {
            return None;
        }
        around(device)
            .filter_map(|p| self.set.get(&p).copied())
            .min()
    }

    /// 区块载入：按方块重记调节器，丢掉已不存在的设置，列出要重套的位置。
    fn load(&mut self, c: ChunkPos, world: &World, block: BlockId, near: &mut BTreeSet<BlockPos>) {
        let Some(chunk) = world.chunk(c) else {
            return;
        };
        self.placed.retain(|p| p.chunk() != c);
        if chunk.palette().contains(&block) {
            let origin = c.origin();
            self.placed.extend(
                chunk
                    .iter()
                    .filter(|&(_, b)| b == block)
                    .map(|(l, _)| origin.offset([l.x.into(), l.y.into(), l.z.into()])),
            );
        }
        let placed = &self.placed;
        self.set.retain(|&p, _| {
            let gone = p.chunk() == c && !placed.contains(&p);
            if gone {
                near.extend(around(p));
            }
            !gone
        });
        for &p in self.set.keys() {
            if around(p).any(|d| d.chunk() == c) {
                near.extend(around(p));
            }
        }
    }
}

impl PowerBlocks {
    /// `block` 是不是登记过的调节器。
    pub fn is_controller(&self, block: BlockId) -> bool {
        self.controls.block == Some(block)
    }

    /// 登记出力优先级调节器方块。
    pub fn register_controller(&mut self, block: BlockId) {
        self.controls.block = Some(block);
    }

    /// 调节器的设置和创造电源的档位跟着方块搬到 `to`，等那里的方块出现时生效。
    pub(crate) fn move_settings(&mut self, from: BlockPos, to: BlockPos) {
        if let Some(value) = self.controls.set.remove(&from) {
            self.controls.set.insert(to, value);
        }
        if let Some(tier) = self.creative.remove(&from) {
            self.creative.insert(to, tier);
        }
    }

    /// 有手动设置的位置。
    pub(crate) fn settings(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.controls
            .set
            .keys()
            .chain(self.creative.keys())
            .copied()
    }

    pub(crate) fn has_settings(&self, pos: BlockPos) -> bool {
        self.controls.set.contains_key(&pos) || self.creative.contains_key(&pos)
    }

    pub(crate) fn forget_settings(&mut self, pos: BlockPos) {
        self.controls.set.remove(&pos);
        self.creative.remove(&pos);
    }

    /// `pos` 是否放着调节器。
    pub fn is_controller_at(&self, pos: BlockPos) -> bool {
        self.controls.placed.contains(&pos)
    }

    /// `pos` 处调节器的设置，0 表示不改。
    pub fn controller_setting(&self, pos: BlockPos) -> u8 {
        self.controls.set.get(&pos).copied().unwrap_or(0)
    }

    /// 改过设置的调节器，按位置排序。
    pub(crate) fn controller_settings(&self) -> impl Iterator<Item = (BlockPos, u8)> + '_ {
        self.controls.set.iter().map(|(&p, &v)| (p, v))
    }
}

impl Factory {
    /// 把 `pos` 处的调节器设为 `value`（0 到 3）并立即生效；那里没有调节器时返回 `false`。
    pub fn set_controller(&mut self, pos: BlockPos, value: u8) -> bool {
        if !self.power.is_controller_at(pos) || value > MAX_PRIORITY_SETTING {
            return false;
        }
        if value == 0 {
            self.power.controls.set.remove(&pos);
        } else {
            self.power.controls.set.insert(pos, value);
        }
        self.apply_controls(around(pos));
        true
    }

    /// 读档：方块随区块流入，设置先按位置留着。
    pub(crate) fn restore_controller(&mut self, pos: BlockPos, value: u8) {
        self.power
            .controls
            .set
            .insert(pos, value.min(MAX_PRIORITY_SETTING));
    }

    /// 跟上方块变化：记下调节器的增减，并让受影响的设备按现在的设置运行。
    /// 只看变化处和载入区块附近，和世界里调节器的总数基本无关。
    pub(crate) fn follow_controls(&mut self, world: &World, events: &[WorldEvent]) {
        let Some(block) = self.power.controls.block else {
            return;
        };
        let mut near = BTreeSet::new();
        for event in events {
            let controls = &mut self.power.controls;
            match *event {
                WorldEvent::BlockChanged { pos, old, new } if old != new => {
                    if new == block {
                        controls.placed.insert(pos);
                        near.extend(around(pos));
                    } else if controls.placed.remove(&pos) {
                        controls.set.remove(&pos);
                        near.extend(around(pos));
                    } else if !controls.set.is_empty() {
                        near.insert(pos);
                    }
                }
                WorldEvent::ChunkLoaded(c) => controls.load(c, world, block, &mut near),
                _ => {}
            }
        }
        self.apply_controls(near);
    }

    /// 让这些位置上的设备按当前设置运行；出力次序变了就重新接一次线。
    fn apply_controls(&mut self, devices: impl IntoIterator<Item = BlockPos>) {
        let mut reordered = false;
        for device in devices {
            reordered |= self.apply_control(device);
        }
        if reordered {
            // 改优先级会换掉电网的布局令牌，计量表等按位置找节点的读数要跟着重接。
            self.rewire_all();
        }
    }

    /// 让 `device` 处的电源、储能或机器按当前设置运行。
    fn apply_control(&mut self, device: BlockPos) -> bool {
        let setting = self.power.controls.at(device);
        let mut reordered = false;
        match self.power.at.get(&device) {
            Some(&Terminal::Source(i, id)) => {
                if let Some(default) = self.power.generators.get(&id).map(|g| g.priority) {
                    let priority = setting.unwrap_or(default);
                    if self.plant.grid().spec().sources[i].priority != priority {
                        self.plant.grid_mut().set_source_priority(i, priority);
                        reordered = true;
                    }
                }
            }
            Some(&Terminal::Store(i, id)) => {
                if let Some(default) = self.power.storages.get(&id).map(|s| s.priority) {
                    let priority = setting.unwrap_or(default);
                    if self.plant.grid().spec().stores[i].priority != priority {
                        self.plant.grid_mut().set_store_priority(i, priority);
                        reordered = true;
                    }
                }
            }
            None => {}
        }
        if let Some(id) = self.machines.machine_at(device) {
            let class = match setting {
                Some(1) => PowerClass::Protected,
                Some(3) => PowerClass::Background,
                _ => PowerClass::Normal,
            };
            if self.plant.machine(id).power_turn().class != class {
                self.plant.machine_mut(id).set_power_class(class);
            }
        }
        reordered
    }
}
