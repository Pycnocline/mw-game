//! 测试用的内存宿主：世界、背包、联网存储与能量都放在映射里。
#![allow(dead_code)]

use mw_mod_gear::host::{AreaHost, BlueprintHost, Cell, CellRead, MachineSettings, Pool};
use std::collections::{BTreeMap, BTreeSet};

/// 区域建造器的内存宿主。
#[derive(Default)]
pub struct MemArea {
    pub blocks: BTreeMap<Cell, u32>,
    pub unloaded: BTreeSet<Cell>,
    pub bag: BTreeMap<u32, u64>,
    pub net: BTreeMap<u32, u64>,
    /// 背包对某方块还能收下多少；未列出的视为很多。
    pub bag_room: BTreeMap<u32, u64>,
    pub energy: u64,
    /// 机器：配置与内部物品数。
    pub machines: BTreeMap<Cell, (MachineSettings, u32)>,
}

impl MemArea {
    pub fn with(bag: u64, energy: u64) -> Self {
        Self {
            bag: BTreeMap::from([(7, bag)]),
            energy,
            ..Self::default()
        }
    }
    pub fn count(&self, b: u32) -> usize {
        self.blocks.values().filter(|v| **v == b).count()
    }
}

impl AreaHost for MemArea {
    fn block(&self, c: Cell) -> Option<u32> {
        (!self.unloaded.contains(&c)).then(|| self.blocks.get(&c).copied().unwrap_or(0))
    }
    fn set_block(&mut self, c: Cell, b: u32) {
        if b == 0 {
            self.blocks.remove(&c);
        } else {
            self.blocks.insert(c, b);
        }
    }
    fn stock(&self, b: u32) -> Pool {
        Pool {
            bag: self.bag.get(&b).copied().unwrap_or(0),
            net: self.net.get(&b).copied().unwrap_or(0),
        }
    }
    fn room(&self, b: u32) -> Pool {
        Pool {
            bag: self.bag_room.get(&b).copied().unwrap_or(1_000_000),
            net: 0,
        }
    }
    fn take(&mut self, b: u32, n: u64, use_net: bool) {
        let from_bag = n.min(self.bag.get(&b).copied().unwrap_or(0));
        *self.bag.entry(b).or_default() -= from_bag;
        if n > from_bag {
            assert!(use_net, "没装取料接口件却动了联网存储");
            *self.net.entry(b).or_default() -= n - from_bag;
        }
    }
    fn give(&mut self, b: u32, n: u64, _use_net: bool) {
        *self.bag.entry(b).or_default() += n;
        if let Some(r) = self.bag_room.get_mut(&b) {
            *r -= n;
        }
    }
    fn energy(&self) -> u64 {
        self.energy
    }
    fn spend_energy(&mut self, n: u64) {
        self.energy -= n;
    }
    fn machine(&self, c: Cell) -> Option<MachineSettings> {
        self.machines.get(&c).map(|m| m.0.clone())
    }
    fn set_machine(&mut self, c: Cell, s: &MachineSettings) -> bool {
        self.machines.get_mut(&c).map(|m| m.0 = s.clone()).is_some()
    }
}

/// 蓝图宿主的内存实现。
#[derive(Default)]
pub struct MemBp {
    pub blocks: BTreeMap<Cell, (String, u8)>,
    pub unloaded: BTreeSet<Cell>,
    pub bag: BTreeMap<String, u32>,
    pub house: BTreeMap<String, u32>,
}

impl BlueprintHost for MemBp {
    fn cell(&self, c: Cell) -> CellRead {
        if self.unloaded.contains(&c) {
            return CellRead::Unloaded;
        }
        self.blocks
            .get(&c)
            .map_or(CellRead::Air, |(id, f)| CellRead::Block(id.clone(), *f))
    }
    fn backpack(&self) -> BTreeMap<String, u32> {
        self.bag.clone()
    }
    fn warehouse(&self) -> BTreeMap<String, u32> {
        self.house.clone()
    }
}
