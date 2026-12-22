//! 池式大堆芯的运转：物料入口收新燃料棒，水换成蒸汽，烧完的燃料棒从出料口退回。
//!
//! 燃烧、升降功率与自动停堆的规则全在 `mw_reactor::pool::Pool`，这里只做口与存档。
//! 每一拍按池水攒的热跟着用汽量升降功率，窗口里设的功率是上限。电网富余时汽轮机停下、蒸汽堵住，堆芯自己降；
//! 缺电时汽轮机多要汽，堆芯自己升。
//! 设备按固定的节拍（[`BEAT_MS`]）和口打交道，所以推进的步长不影响结果；一拍的蒸汽远小于一个口的罐容。

use crate::balance::{RODS_PER_ASSEMBLY, STEAM_ML_PER_HEAT, UNSHELTERED_PERMILLE};
use crate::device::{Beat, Device, Ids, Run, Supply, BEAT_MS};
use crate::ports::{Ports, Role};
use crate::status::Stall;
use mw_reactor::pool::{Pool, HEAT_PER_S, PER_MHEAT, SLOTS};

/// 烧 1 毫升蒸汽要的热，单位是堆芯账本的“份”。
const ML_SHARES: u64 = 1000 / STEAM_ML_PER_HEAT * PER_MHEAT;
/// 满盘满功率每秒的蒸汽毫升数，也是窗口里功率设定的 100%。
pub const FULL_STEAM_ML_S: u64 = SLOTS * HEAT_PER_S * STEAM_ML_PER_HEAT;

/// 池式大堆芯的状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PoolCore {
    pool: Pool,
    beat: Beat,
    /// 已取走、还没凑满 1 毫升蒸汽的热（份）。
    carry: u64,
    /// 烧完了、出料口还没放得下的燃料棒。它们占着格架，不退出去就装不进新的。
    spent_rods: u64,
    /// 离“不在换料”还有多久（毫秒）。只给画面看，不进存档。
    refuel_ms: u64,
}

/// 最近一次有燃料棒进出后，多久之内算在换料（毫秒）。
const REFUEL_HOLD_MS: u64 = 5_000;

impl Default for PoolCore {
    fn default() -> Self {
        Self::new()
    }
}

impl PoolCore {
    /// 新堆芯，没有燃料，功率设在满档；进合格的厂房之前按露天限功率。
    pub fn new() -> Self {
        let mut pool = Pool::new();
        pool.set_power(1000);
        pool.set_limit(UNSHELTERED_PERMILLE);
        Self {
            pool,
            beat: Beat::default(),
            carry: 0,
            spent_rods: 0,
            refuel_ms: 0,
        }
    }

    /// 读回 [`Device::save`] 的字节。
    pub fn restore(bytes: &[u8]) -> Option<Self> {
        let (head, pool) = bytes.split_first_chunk::<24>()?;
        let word = |i: usize| u64::from_le_bytes(head[i * 8..][..8].try_into().expect("八字节"));
        let pool = Pool::decode(pool).ok()?;
        let core = Self {
            beat: Beat::from_wait(word(0))?,
            carry: word(1),
            spent_rods: word(2),
            refuel_ms: 0,
            pool,
        };
        (core.carry < ML_SHARES && core.free_slots().is_some()).then_some(core)
    }

    /// 内部堆芯，测试读。
    pub fn pool(&self) -> &Pool {
        &self.pool
    }

    /// 还空着几个组件位；组件和没退走的乏燃料合起来超过一盘时为 `None`。
    fn free_slots(&self) -> Option<u64> {
        let waiting = self.spent_rods.div_ceil(RODS_PER_ASSEMBLY);
        SLOTS.checked_sub(self.pool.assemblies().checked_add(waiting)?)
    }

    fn return_spent(&mut self, r: &Run<'_>) {
        if let (Some(item), 1..) = (r.ids.item("fission_rod_spent"), self.spent_rods) {
            let n = u32::try_from(self.spent_rods).unwrap_or(u32::MAX);
            let out = u64::from(r.ports.put_items(Role::ItemOut, item, n));
            self.spent_rods -= out;
            self.note_moved(out);
        }
    }

    fn load_fresh(&mut self, r: &Run<'_>) {
        let Some(item) = r.ids.item("fission_rod_fresh") else {
            return;
        };
        let have = u64::from(r.ports.items_in(Role::ItemIn, item)) / RODS_PER_ASSEMBLY;
        let n = have.min(self.free_slots().unwrap_or(0));
        // `n` 不超过一盘，乘上每件的根数远小于 u32 上限。
        r.ports
            .take_items(Role::ItemIn, item, (n * RODS_PER_ASSEMBLY) as u32);
        self.pool.load(n);
        self.note_moved(n);
    }

    fn note_moved(&mut self, n: u64) {
        if n > 0 {
            self.refuel_ms = REFUEL_HOLD_MS;
        }
    }

    fn step(&mut self, r: &Run<'_>) {
        self.refuel_ms = self.refuel_ms.saturating_sub(BEAT_MS);
        self.return_spent(r);
        self.load_fresh(r);
        let fluids = r.ids.fluid("steam").zip(r.ids.fluid("water"));
        let ml = fluids.map_or(0, |(steam, water)| {
            r.ports
                .fluid_space(Role::SteamOut, steam)
                .min(r.ports.fluid_in(Role::FluidIn, water))
        });
        let budget = (u64::from(ml) * ML_SHARES).saturating_sub(self.carry);
        self.pool.follow();
        let step = self.pool.advance(BEAT_MS, budget);
        self.spent_rods += step.spent * RODS_PER_ASSEMBLY;
        let heat = self.carry + step.taken;
        self.carry = heat % ML_SHARES;
        // 热预算由水量和空位折算而来，所以这里取的水、放的汽都一定装得下。
        if let (Some((steam, water)), Ok(ml @ 1..)) = (fluids, u32::try_from(heat / ML_SHARES)) {
            r.ports.drain_fluid(Role::FluidIn, water, ml);
            r.ports.fill_fluid(Role::SteamOut, steam, ml);
        }
    }
}

impl Device for PoolCore {
    fn run(&mut self, r: Run<'_>) -> Supply {
        for _ in 0..self.beat.pass(r.dt_ms) {
            self.step(&r);
        }
        Supply::None {
            running: self.pool.heat_per_s() > 0,
        }
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        Some(now_ms.saturating_add(self.beat.wait_ms()))
    }

    /// 以蒸汽流量设定功率：满盘满功率是 [`FULL_STEAM_ML_S`]。
    fn set_valve(&mut self, ml_s: u64) -> bool {
        self.pool
            .set_power(ml_s.min(FULL_STEAM_ML_S) * 1000 / FULL_STEAM_ML_S);
        true
    }

    fn valve_range(&self) -> Option<(u64, u64, u64)> {
        let now = self.pool.power_setting() * FULL_STEAM_ML_S / 1000;
        Some((now, FULL_STEAM_ML_S, FULL_STEAM_ML_S))
    }

    fn steam_ml_s(&self) -> u64 {
        self.pool.heat_per_s() * STEAM_ML_PER_HEAT
    }

    fn refuelling(&self) -> bool {
        self.refuel_ms > 0
    }

    fn set_shelter(&mut self, qualified: bool) {
        self.pool.set_limit(if qualified {
            1000
        } else {
            UNSHELTERED_PERMILLE
        });
    }

    fn shelter(&self) -> Option<bool> {
        Some(self.pool.power_limit() == 1000)
    }

    fn stall(&self, ports: &Ports, ids: &Ids) -> Option<Stall> {
        if self.pool.assemblies() == 0 {
            return Some(Stall::NoFuel);
        }
        if self.pool.power_setting() == 0 {
            return Some(Stall::TurnedOff);
        }
        let dry = ports.fluid_in(Role::FluidIn, ids.fluid("water")?) == 0;
        match (self.pool.is_tripped() || self.pool.is_idle(), dry) {
            (_, true) => Some(Stall::NoWater),
            (true, false) => Some(Stall::SteamBlocked),
            (false, false) => None,
        }
    }

    fn save(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for v in [self.beat.wait_ms(), self.carry, self.spent_rods] {
            out.extend(v.to_le_bytes());
        }
        out.extend(self.pool.encode());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_roundtrips_and_rejects_impossible_books() {
        let mut core = PoolCore::new();
        core.pool.load(60);
        core.pool.advance(1_234, 0);
        core.beat.pass(130);
        core.carry = ML_SHARES - 1;
        core.spent_rods = 4 * RODS_PER_ASSEMBLY;
        assert_eq!(PoolCore::restore(&core.save()).unwrap(), core);
        // 60 件加 4 件乏燃料正好一盘，多一根就放不下。
        core.spent_rods += 1;
        assert!(PoolCore::restore(&core.save()).is_none());
        core.spent_rods = 0;
        core.carry = ML_SHARES;
        assert!(PoolCore::restore(&core.save()).is_none());
        assert!(PoolCore::restore(&[0; 9]).is_none());
    }

    #[test]
    fn power_is_set_by_steam_flow() {
        let mut core = PoolCore::new();
        assert_eq!(core.valve_range(), Some((32_000, 32_000, 32_000)));
        assert!(core.set_valve(16_000));
        assert_eq!(core.pool.power_setting(), 500);
        assert!(core.set_valve(99_999));
        assert_eq!(core.pool.power_setting(), 1000);
    }
}
