//! 盘架里的盘：每个盘架固定 [`SLOTS`] 个盘位，盘按介质和级别记账，内容随盘走。
//!
//! 同一网络里在线盘架的盘合成一个 [`Vault`]，存取经 `Vault` 的优先级规则。
//! 盘架被拆时盘不丢，由调用方通过 [`Racks::take_all`] 取回还给玩家。

use std::collections::BTreeMap;

use mw_vault::media::{Medium, Store};
use mw_vault::vault::Vault;
use mw_world::BlockPos;

/// 一个盘架的盘位数。
pub const SLOTS: usize = 8;

pub type Disk = Store;

#[derive(Clone, Debug, Default)]
pub struct Racks {
    racks: BTreeMap<BlockPos, [Option<Disk>; SLOTS]>,
}

impl Racks {
    pub fn new() -> Self {
        Self::default()
    }

    /// 插入一张盘。盘位被占或超出范围时原样退回。
    pub fn insert(&mut self, rack: BlockPos, slot: usize, disk: Disk) -> Result<(), Disk> {
        let slots = self.racks.entry(rack).or_default();
        match slots.get_mut(slot) {
            Some(s @ None) => {
                *s = Some(disk);
                Ok(())
            }
            _ => Err(disk),
        }
    }

    pub fn eject(&mut self, rack: BlockPos, slot: usize) -> Option<Disk> {
        self.racks.get_mut(&rack)?.get_mut(slot)?.take()
    }

    /// 放进第一个空盘位，返回盘位号。没有空位时原样退回。
    pub fn insert_first(&mut self, rack: BlockPos, disk: Disk) -> Result<usize, Disk> {
        let slots = self.racks.entry(rack).or_default();
        match slots.iter().position(Option::is_none) {
            Some(i) => {
                slots[i] = Some(disk);
                Ok(i)
            }
            None => Err(disk),
        }
    }

    /// 取出编号最大的那张盘。
    pub fn eject_last(&mut self, rack: BlockPos) -> Option<Disk> {
        self.racks
            .get_mut(&rack)?
            .iter_mut()
            .rev()
            .find_map(Option::take)
    }

    /// 有盘的盘架位置。
    pub fn positions(&self) -> Vec<BlockPos> {
        self.racks.keys().copied().collect()
    }

    /// 取走一个盘架上的全部盘，盘架拆除时用。
    pub fn take_all(&mut self, rack: BlockPos) -> Vec<Disk> {
        self.racks
            .remove(&rack)
            .map(|s| s.into_iter().flatten().collect())
            .unwrap_or_default()
    }

    pub fn disks_in(&self, rack: BlockPos) -> usize {
        self.racks
            .get(&rack)
            .map_or(0, |s| s.iter().flatten().count())
    }

    pub fn disk(&self, rack: BlockPos, slot: usize) -> Option<&Disk> {
        self.racks.get(&rack)?.get(slot)?.as_ref()
    }

    /// 稳定的存储编号：位置与盘位混合，同一个盘永远同一个编号。
    pub fn store_id(rack: BlockPos, slot: usize) -> u64 {
        let k = |v: i32| u64::from(v as u32);
        (((k(rack.x) << 40) ^ (k(rack.y) << 20) ^ k(rack.z)) << 3) | slot as u64
    }

    /// 把给定盘架的盘合成一张库网，取用后用 [`Racks::write_back`] 写回。
    pub fn assemble(&self, online: &[BlockPos]) -> Vault {
        let mut vault = Vault::new();
        for &rack in online {
            for (slot, disk) in self.racks.get(&rack).into_iter().flatten().enumerate() {
                if let Some(d) = disk {
                    vault.add_disk(Self::store_id(rack, slot), d.clone());
                }
            }
        }
        vault
    }

    /// 把库网里改过的盘内容写回盘架。
    pub fn write_back(&mut self, online: &[BlockPos], vault: &Vault) {
        for &rack in online {
            let Some(slots) = self.racks.get_mut(&rack) else {
                continue;
            };
            for (slot, disk) in slots.iter_mut().enumerate() {
                if let (Some(d), Some(s)) = (disk, vault.store(Self::store_id(rack, slot))) {
                    *d = s.clone();
                }
            }
        }
    }

    pub(crate) fn raw(&self) -> &BTreeMap<BlockPos, [Option<Disk>; SLOTS]> {
        &self.racks
    }
}

/// 介质的短码，存档用。
pub(crate) fn medium_code(m: Medium) -> u8 {
    match m {
        Medium::Item => 0,
        Medium::Fluid => 1,
    }
}
