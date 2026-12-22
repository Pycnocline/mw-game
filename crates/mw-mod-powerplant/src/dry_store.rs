//! 干式贮存场的运转：物料入口收冷却燃料棒，余热经能量口常开地发一点电，放完后从出料口交出陈化燃料棒。
//!
//! 计时与余热的规则全在 `mw_reactor::dry_store::DryStore`，这里只做口与存档，节拍同大堆芯。

use crate::balance::RODS_PER_ASSEMBLY;
use crate::device::{Beat, Device, Ids, Run, Supply, BEAT_MS};
use crate::ports::{Ports, Role};
use crate::status::Stall;
use mw_reactor::dry_store::DryStore as Rules;

/// 干式贮存场的状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DryStore {
    store: Rules,
    beat: Beat,
}

impl DryStore {
    /// 空场。
    pub fn new() -> Self {
        Self::default()
    }

    /// 读回 [`Device::save`] 的字节。
    pub fn restore(bytes: &[u8]) -> Option<Self> {
        let (wait, store) = bytes.split_first_chunk::<8>()?;
        Some(Self {
            beat: Beat::from_wait(u64::from_le_bytes(*wait))?,
            store: Rules::decode(store).ok()?,
        })
    }

    /// 陈化的整件交出去；出料口放不下一整件就留在桶里。
    fn hand_out(&mut self, r: &Run<'_>) {
        let Some(item) = r.ids.item("fission_rod_aged") else {
            return;
        };
        let room = u64::from(r.ports.item_space(Role::ItemOut, item)) / RODS_PER_ASSEMBLY;
        let rods = self.store.take(room) * RODS_PER_ASSEMBLY;
        // 不超过一场，远小于 u32 上限；空位刚数过，一定放得下。
        r.ports.put_items(Role::ItemOut, item, rods as u32);
    }

    fn take_in(&mut self, r: &Run<'_>) {
        let Some(item) = r.ids.item("fission_rod_cooled") else {
            return;
        };
        let have = u64::from(r.ports.items_in(Role::ItemIn, item)) / RODS_PER_ASSEMBLY;
        let rods = self.store.put(have) * RODS_PER_ASSEMBLY;
        r.ports.take_items(Role::ItemIn, item, rods as u32);
    }
}

impl Device for DryStore {
    fn run(&mut self, r: Run<'_>) -> Supply {
        for _ in 0..self.beat.pass(r.dt_ms) {
            self.hand_out(&r);
            self.take_in(&r);
            self.store.advance(BEAT_MS);
        }
        Supply::Free(self.store.power())
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        Some(now_ms.saturating_add(self.beat.wait_ms()))
    }

    fn stall(&self, _ports: &Ports, _ids: &Ids) -> Option<Stall> {
        Some(match self.store.aged() {
            0 => Stall::NoFuel,
            _ => Stall::OutputBlocked,
        })
    }

    fn save(&self) -> Vec<u8> {
        let mut out = self.beat.wait_ms().to_le_bytes().to_vec();
        out.extend(self.store.encode());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_roundtrips_and_rejects_short_books() {
        let mut d = DryStore::new();
        d.store.put(5);
        d.store.advance(9_000_000);
        d.store.put(2);
        d.beat.pass(130);
        let back = DryStore::restore(&d.save()).unwrap();
        assert_eq!(back.save(), d.save());
        // 五件过了前半段，每秒各 1；两件刚入库，每秒各 2。
        assert_eq!(back.store.power(), 9);
        assert!(DryStore::restore(&[0; 9]).is_none());
    }
}
