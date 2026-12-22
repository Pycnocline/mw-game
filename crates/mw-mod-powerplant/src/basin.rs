//! 乏燃料水池的运转：物料入口收大堆芯退回的乏燃料棒，泡够时间后从出料口交出冷却燃料棒，一直耗水。
//!
//! 计时与耗水的规则全在 `mw_reactor::basin::Basin`，这里只做口与存档，节拍同大堆芯。

use crate::balance::RODS_PER_ASSEMBLY;
use crate::device::{Beat, Device, Ids, Run, Supply, BEAT_MS};
use crate::ports::{Ports, Role};
use crate::status::Stall;
use mw_reactor::basin::{Basin, PER_ML};

/// 乏燃料水池的状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FuelBasin {
    basin: Basin,
    beat: Beat,
    /// 已经蒸发、还没凑满 1 毫升去扣的水（份）。
    carry: u64,
}

impl FuelBasin {
    /// 空水池。
    pub fn new() -> Self {
        Self::default()
    }

    /// 读回 [`Device::save`] 的字节。
    pub fn restore(bytes: &[u8]) -> Option<Self> {
        let (head, basin) = bytes.split_first_chunk::<16>()?;
        let word = |i: usize| u64::from_le_bytes(head[i * 8..][..8].try_into().expect("八字节"));
        let out = Self {
            beat: Beat::from_wait(word(0))?,
            carry: word(1),
            basin: Basin::decode(basin).ok()?,
        };
        (out.carry < PER_ML).then_some(out)
    }

    /// 凉透的整件交出去；出料口放不下一整件就留在池里。
    fn hand_out(&mut self, r: &Run<'_>) {
        let Some(item) = r.ids.item("fission_rod_cooled") else {
            return;
        };
        let room = u64::from(r.ports.item_space(Role::ItemOut, item)) / RODS_PER_ASSEMBLY;
        let rods = self.basin.take(room) * RODS_PER_ASSEMBLY;
        // 不超过一池，远小于 u32 上限；空位刚数过，一定放得下。
        r.ports.put_items(Role::ItemOut, item, rods as u32);
    }

    fn take_in(&mut self, r: &Run<'_>) {
        let Some(item) = r.ids.item("fission_rod_spent") else {
            return;
        };
        let have = u64::from(r.ports.items_in(Role::ItemIn, item)) / RODS_PER_ASSEMBLY;
        let rods = self.basin.put(have) * RODS_PER_ASSEMBLY;
        r.ports.take_items(Role::ItemIn, item, rods as u32);
    }

    fn step(&mut self, r: &Run<'_>) {
        self.hand_out(r);
        self.take_in(r);
        let Some(water) = r.ids.fluid("water") else {
            return;
        };
        let have = u64::from(r.ports.fluid_in(Role::FluidIn, water));
        let budget = (have * PER_ML).saturating_sub(self.carry);
        let used = self.carry + self.basin.advance(BEAT_MS, budget);
        self.carry = used % PER_ML;
        // 预算由罐里的水折算而来，所以这里一定抽得到。
        let ml = u32::try_from(used / PER_ML).unwrap_or(u32::MAX);
        r.ports.drain_fluid(Role::FluidIn, water, ml);
    }
}

impl Device for FuelBasin {
    fn run(&mut self, r: Run<'_>) -> Supply {
        for _ in 0..self.beat.pass(r.dt_ms) {
            self.step(&r);
        }
        Supply::None {
            running: self.basin.hot() > 0,
        }
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        Some(now_ms.saturating_add(self.beat.wait_ms()))
    }

    fn stall(&self, ports: &Ports, ids: &Ids) -> Option<Stall> {
        if self.basin.hot() == 0 {
            return Some(match self.basin.cooled() {
                0 => Stall::NoFuel,
                _ => Stall::OutputBlocked,
            });
        }
        (ports.fluid_in(Role::FluidIn, ids.fluid("water")?) == 0).then_some(Stall::NoWater)
    }

    fn save(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for v in [self.beat.wait_ms(), self.carry] {
            out.extend(v.to_le_bytes());
        }
        out.extend(self.basin.encode());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_roundtrips_and_rejects_impossible_books() {
        let mut b = FuelBasin::new();
        b.basin.put(5);
        b.basin.advance(1_234, u64::MAX);
        b.beat.pass(130);
        b.carry = PER_ML - 1;
        let back = FuelBasin::restore(&b.save()).unwrap();
        assert_eq!(back.save(), b.save());
        assert_eq!(back.basin.next_ready_ms(), b.basin.next_ready_ms());
        b.carry = PER_ML;
        assert!(FuelBasin::restore(&b.save()).is_none());
        assert!(FuelBasin::restore(&[0; 9]).is_none());
    }
}
