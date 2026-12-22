//! 盘架里的盘：每个盘架固定 [`SLOTS`] 个盘位，盘按介质和级别记账，内容随盘走。
//!
//! 同一网络里在线盘架的盘经 [`Racks::net`] 合并存取，内容就地修改，不复制盘。
//! 盘架被拆时盘不丢，由调用方通过 [`Racks::take_all`] 取回还给玩家。

use std::collections::BTreeMap;

use mw_vault::media::{Medium, Store};
use mw_vault::vault::StoreId;
use mw_world::{BlockPos, ChunkPos, CHUNK_SIZE};

use crate::nets::{NetStock, Nets};
use crate::topology::RackList;

/// 一个盘架的盘位数。
pub const SLOTS: usize = 8;

pub type Disk = Store;

#[derive(Clone, Debug, Default)]
pub struct Racks {
    pub(crate) racks: BTreeMap<BlockPos, [Option<Disk>; SLOTS]>,
    /// 用过的网络各有一份索引。盘位的每次变化都要同步进来。
    pub(crate) nets: Nets,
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
                self.nets.track(rack, slot, &disk, true);
                *s = Some(disk);
                Ok(())
            }
            _ => Err(disk),
        }
    }

    pub fn eject(&mut self, rack: BlockPos, slot: usize) -> Option<Disk> {
        let disk = self.racks.get_mut(&rack)?.get_mut(slot)?.take()?;
        self.nets.track(rack, slot, &disk, false);
        Some(disk)
    }

    /// 放进第一个空盘位，返回盘位号。没有空位时原样退回。
    pub fn insert_first(&mut self, rack: BlockPos, disk: Disk) -> Result<usize, Disk> {
        let slots = self.racks.entry(rack).or_default();
        match slots.iter().position(Option::is_none) {
            Some(i) => {
                self.nets.track(rack, i, &disk, true);
                slots[i] = Some(disk);
                Ok(i)
            }
            None => Err(disk),
        }
    }

    /// 取出编号最大的那张盘。
    pub fn eject_last(&mut self, rack: BlockPos) -> Option<Disk> {
        let slot = self.racks.get(&rack)?.iter().rposition(Option::is_some)?;
        self.eject(rack, slot)
    }

    /// 有盘的盘架位置。
    pub fn positions(&self) -> Vec<BlockPos> {
        self.racks.keys().copied().collect()
    }

    /// 该位置有没有盘架记录（取空了盘的也算）。
    pub fn contains(&self, rack: BlockPos) -> bool {
        self.racks.contains_key(&rack)
    }

    /// `chunk` 里有记录的盘架位置，按位置升序。区块外的位置按坐标段整段跳过，不逐个走。
    pub fn positions_in(&self, chunk: ChunkPos) -> impl Iterator<Item = BlockPos> + '_ {
        let lo = chunk.origin();
        let hi = lo.offset([CHUNK_SIZE - 1; 3]);
        let mut from = lo;
        std::iter::from_fn(move || loop {
            if from > hi {
                return None;
            }
            let (&p, _) = self.racks.range(from..=hi).next()?;
            // 下一个可能落在区块里的位置；`p` 不早于 `from`，所以每次都往前走。
            from = if p.y < lo.y {
                BlockPos::new(p.x, lo.y, lo.z)
            } else if p.y > hi.y {
                BlockPos::new(p.x + 1, lo.y, lo.z)
            } else if p.z < lo.z {
                BlockPos::new(p.x, p.y, lo.z)
            } else if p.z >= hi.z {
                BlockPos::new(p.x, p.y + 1, lo.z)
            } else {
                BlockPos::new(p.x, p.y, p.z + 1)
            };
            if p.chunk() == chunk {
                return Some(p);
            }
        })
    }

    /// 取走一个盘架上的全部盘，盘架拆除时用。
    pub fn take_all(&mut self, rack: BlockPos) -> Vec<Disk> {
        // 巨库的内容不是盘，带不走，留在原位。
        if self.is_bulk(rack) {
            return Vec::new();
        }
        let slots = self.racks.remove(&rack).unwrap_or_default();
        for (slot, disk) in slots.iter().enumerate() {
            if let Some(d) = disk {
                self.nets.track(rack, slot, d, false);
            }
        }
        slots.into_iter().flatten().collect()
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
    pub fn store_id(rack: BlockPos, slot: usize) -> StoreId {
        let k = |v: i32| u64::from(v as u32);
        (((k(rack.x) << 40) ^ (k(rack.y) << 20) ^ k(rack.z)) << 3) | slot as u64
    }

    /// 把给定盘架合并成一张库网来存取。首次使用时建索引，之后沿用。
    /// 名单为空，或极远坐标压缩后有两个盘架得到同一个存储编号时返回 `None`。
    pub fn net(&mut self, online: &RackList) -> Option<NetStock<'_>> {
        let view = self.nets.open(&self.racks, online)?;
        Some(NetStock { racks: self, view })
    }

    /// 摆放变化后调用，`current` 是现有的全部名单。名单只差几个盘架的索引就地增减，
    /// 不再存在的网络丢掉索引。不调用不影响存取结果，只是旧索引会一直占内存。
    pub fn retarget<'a>(&mut self, current: impl Iterator<Item = &'a RackList>) {
        self.nets.retarget(&self.racks, current);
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
