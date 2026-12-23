//! 机柜方块的位置和插槽内容。

use mw_world::{coord, BlockPos};
use std::collections::BTreeMap;

use mw_rack::{stack_of, Cabinet, Catalog, Slot, Totals, SLOTS_PER_BLOCK};

use crate::Part;

/// 一格机柜方块里的插槽。
pub(crate) type Block = [Slot; SLOTS_PER_BLOCK];

/// 插拔被拒的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// 这里不是机柜，或插槽号超出这一柜。
    NoSlot,
    /// 插槽已经有东西。
    Occupied,
    /// 处理器、内存和软件要先有服务器机箱。
    NeedsServer,
}

/// 点开机柜任一格看到的整柜。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CabinetView {
    /// 最下面一格的位置。
    pub base: BlockPos,
    /// 几格高。
    pub height: usize,
    /// 自下而上的全部插槽。
    pub slots: Vec<Slot>,
}

/// 世界里全部机柜。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cabinets {
    pub(crate) blocks: BTreeMap<BlockPos, Block>,
}

fn above(pos: BlockPos, dy: i32) -> BlockPos {
    BlockPos::new(pos.x, pos.y + coord(dy), pos.z)
}

/// 从一个插槽里拆下来的全部部件，机箱在前。
fn parts_of(slot: Slot) -> Vec<Part> {
    match slot {
        Slot::Empty => Vec::new(),
        Slot::Appliance(id) => vec![Part::Appliance(id)],
        Slot::Server {
            cpu,
            memory,
            software,
        } => [
            Some(Part::Chassis),
            cpu.map(Part::Cpu),
            memory.map(Part::Memory),
            software.map(Part::Software),
        ]
        .into_iter()
        .flatten()
        .collect(),
    }
}

impl Cabinets {
    /// 空场地。
    pub fn new() -> Self {
        Self::default()
    }

    /// 这里放下了一格机柜。已经登记过的位置内容不变。
    pub fn place(&mut self, pos: BlockPos) {
        self.blocks.entry(pos).or_default();
    }

    /// 这一格被拆了。返回它插槽里的全部部件，其余各格的内容不动。
    pub fn remove(&mut self, pos: BlockPos) -> Vec<Part> {
        let slots = self.blocks.remove(&pos).unwrap_or_default();
        slots.into_iter().flat_map(parts_of).collect()
    }

    /// 全部机柜方块位置，按坐标升序。
    pub fn positions(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.blocks.keys().copied()
    }

    /// 这里是不是登记过的机柜方块。
    pub fn contains(&self, pos: BlockPos) -> bool {
        self.blocks.contains_key(&pos)
    }

    /// `pos` 所在那一柜最下面一格和高度。
    fn stack(&self, pos: BlockPos) -> Option<(BlockPos, usize)> {
        if !self.contains(pos) {
            return None;
        }
        let mut below = 0;
        while self.contains(above(pos, -(below + 1))) {
            below += 1;
        }
        let bottom = above(pos, -below);
        let mut run = below as usize + 1;
        while self.contains(above(bottom, run as i32)) {
            run += 1;
        }
        let s = stack_of(run, below as usize)?;
        Some((above(bottom, s.base as i32), s.height))
    }

    /// 点开 `pos` 这一格看到的整柜。
    pub fn view(&self, pos: BlockPos) -> Option<CabinetView> {
        let (base, height) = self.stack(pos)?;
        let slots = (0..height)
            .flat_map(|i| self.blocks[&above(base, i as i32)].clone())
            .collect();
        Some(CabinetView {
            base,
            height,
            slots,
        })
    }

    /// 整柜第 `index` 个插槽（自下而上）。
    fn slot_mut(&mut self, pos: BlockPos, index: usize) -> Result<&mut Slot, Refusal> {
        let (base, height) = self.stack(pos).ok_or(Refusal::NoSlot)?;
        if index >= height * SLOTS_PER_BLOCK {
            return Err(Refusal::NoSlot);
        }
        let block = above(base, (index / SLOTS_PER_BLOCK) as i32);
        let block = self.blocks.get_mut(&block).ok_or(Refusal::NoSlot)?;
        Ok(&mut block[index % SLOTS_PER_BLOCK])
    }

    /// 插一件部件。成功后调用方从背包扣掉它；失败时什么都不变。
    pub fn insert(&mut self, pos: BlockPos, index: usize, part: Part) -> Result<(), Refusal> {
        let slot = self.slot_mut(pos, index)?;
        match (part, slot) {
            (Part::Appliance(id), s @ Slot::Empty) => *s = Slot::Appliance(id),
            (Part::Chassis, s @ Slot::Empty) => {
                *s = Slot::Server {
                    cpu: None,
                    memory: None,
                    software: None,
                }
            }
            (Part::Appliance(_) | Part::Chassis, _) => return Err(Refusal::Occupied),
            (Part::Cpu(t), Slot::Server { cpu, .. }) if cpu.is_none() => *cpu = Some(t),
            (Part::Memory(t), Slot::Server { memory, .. }) if memory.is_none() => *memory = Some(t),
            (Part::Software(id), Slot::Server { software, .. }) if software.is_none() => {
                *software = Some(id)
            }
            (_, Slot::Server { .. }) => return Err(Refusal::Occupied),
            _ => return Err(Refusal::NeedsServer),
        }
        Ok(())
    }

    /// 把一个插槽整个拆空，返回拆下的部件（服务器连同里面的配件）。
    pub fn take(&mut self, pos: BlockPos, index: usize) -> Vec<Part> {
        self.slot_mut(pos, index)
            .map_or_else(|_| Vec::new(), |s| parts_of(std::mem::take(s)))
    }

    /// 汇总 `members` 所在的机柜（同一柜只算一次）。任一格 `powered` 时整柜满效。
    pub fn totals(
        &self,
        catalog: &Catalog,
        members: impl IntoIterator<Item = BlockPos>,
        powered: impl Fn(BlockPos) -> bool,
    ) -> Totals {
        let mut stacks = BTreeMap::new();
        for pos in members {
            if let Some((base, height)) = self.stack(pos) {
                stacks.insert(base, height);
            }
        }
        let cabinets: Vec<Cabinet> = stacks
            .into_iter()
            .filter_map(|(base, height)| {
                let slots = self.view(base)?.slots;
                let full = (0..height).any(|i| powered(above(base, i as i32)));
                Some(Cabinet { slots, full })
            })
            .collect();
        Totals::of(catalog, &cabinets)
    }
}
