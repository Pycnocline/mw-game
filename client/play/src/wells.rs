//! 井口：把抽水机一类“来源配方”接到地下流体田。
//!
//! 机器包只认 [`SourceGate`]，不认识田；田的规则在 `mw-fluidfield`，分布在
//! `mw-worldgen`。本模块是三者之间唯一的接缝：按机器所在的柱查田，田里的流体和
//! 配方要的流体对得上才抽，抽到多少这一批就出多少，空田或流体不对就是空转。

use mw_fluidfield::{Field, FieldMap, Ledger, LedgerSave, CYCLE_MS};
use mw_machine::{FluidId, SourceGate};
use mw_save::Persist;
use mw_world::BlockPos;

pub(crate) use mw_fluidfield::DOMAIN;
use mw_worldgen::LatticeFields;
use std::collections::BTreeMap;

/// 一台设备在一个田上的待取量。
struct Tap {
    /// 这个周期已从田里扣出、还没被批次取走的量，毫升。
    owed: u32,
    /// 下一次可以再从田里结算一个周期的游戏时间，毫秒。
    ready_at: u64,
}

pub(crate) struct Wells {
    map: LatticeFields,
    ledger: Ledger,
    /// 配方里的流体编号对应田里的流体名。
    names: BTreeMap<FluidId, String>,
    taps: BTreeMap<BlockPos, Tap>,
    now: u64,
}

impl Wells {
    pub(crate) fn new(seed: i64, names: BTreeMap<FluidId, String>) -> Self {
        Wells {
            map: LatticeFields::new(seed),
            ledger: Ledger::new(),
            names,
            taps: BTreeMap::new(),
            now: 0,
        }
    }

    /// 游戏时间前进，田按停抽时间慢慢恢复。
    pub(crate) fn advance(&mut self, dt_ms: u64) {
        self.now += dt_ms;
        self.ledger.advance(dt_ms);
    }

    /// 这个位置下面的田，用于界面显示。
    pub(crate) fn field_at(&self, pos: BlockPos) -> Option<Field> {
        self.map.field_at(i64::from(pos.x), i64::from(pos.z))
    }

    pub(crate) fn save(&mut self) -> Vec<u8> {
        LedgerSave(&mut self.ledger).save_state()
    }

    pub(crate) fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        LedgerSave(&mut self.ledger).load_state(bytes)
    }
}

impl SourceGate for Wells {
    /// 每台设备每个 10 秒周期按田的规则结算一次产量，批次从这个量里取；
    /// 取空后到下一个周期之前都是空转。
    fn draw(&mut self, pos: BlockPos, fluid: FluidId, wanted: u32) -> u32 {
        let Some(field) = self.field_at(pos) else {
            return 0;
        };
        if self.names.get(&fluid).map(String::as_str) != Some(field.fluid.as_str()) {
            return 0;
        }
        let tap = self.taps.entry(pos).or_insert(Tap {
            owed: 0,
            ready_at: 0,
        });
        if tap.owed == 0 && self.now >= tap.ready_at {
            tap.owed = self.ledger.draw(&field);
            tap.ready_at = self.now + CYCLE_MS;
        }
        let give = wanted.min(tap.owed);
        tap.owed -= give;
        give
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wells_with(seed: i64) -> Wells {
        let names = [(1, "water"), (2, "crude_oil"), (3, "light_gas")]
            .into_iter()
            .map(|(i, n)| (i, n.to_string()))
            .collect();
        Wells::new(seed, names)
    }

    /// 找一个有指定流体的田的中心列。
    fn find(w: &Wells, fluid: &str) -> (BlockPos, Field) {
        for x in (-3000..3000).step_by(48) {
            let p = BlockPos::new(x, 40, 0);
            if let Some(f) = w.field_at(p).filter(|f| f.fluid == fluid) {
                return (p, f);
            }
        }
        panic!("没有 {fluid} 田");
    }

    #[test]
    fn a_tap_gets_one_cycle_then_waits_for_the_next() {
        let mut w = wells_with(9);
        let (p, f) = find(&w, "water");
        assert_eq!(w.draw(p, 1, 1_000_000), f.rate);
        assert_eq!(w.draw(p, 1, 1_000), 0);
        w.advance(CYCLE_MS - 1);
        assert_eq!(w.draw(p, 1, 1_000), 0);
        w.advance(1);
        // 第二个周期按储量折算，略少于基础产率。
        let second = w.draw(p, 1, 1_000_000);
        assert!(second > 0 && second <= f.rate, "{second}");
    }

    #[test]
    fn a_batch_takes_only_what_it_wants_and_the_rest_waits() {
        let mut w = wells_with(9);
        let (p, f) = find(&w, "water");
        assert_eq!(w.draw(p, 1, 300), 300);
        assert_eq!(w.draw(p, 1, 100_000), f.rate - 300);
    }

    #[test]
    fn the_wrong_fluid_or_no_field_gives_nothing() {
        let mut w = wells_with(9);
        let (p, _) = find(&w, "water");
        assert_eq!(w.draw(p, 2, 1_000), 0);
        assert_eq!(w.draw(p, 99, 1_000), 0);
    }

    #[test]
    fn two_taps_on_one_field_settle_in_call_order() {
        let mut w = wells_with(9);
        let (p, f) = find(&w, "water");
        let q = BlockPos::new(p.x, p.y + 1, p.z);
        let a = w.draw(p, 1, 1_000_000);
        let b = w.draw(q, 1, 1_000_000);
        assert_eq!(a, f.rate);
        assert!(b < a, "后一台看到前一台扣减后的储量：{a} {b}");
    }

    #[test]
    fn the_ledger_survives_save_and_load() {
        let mut w = wells_with(9);
        let (p, _) = find(&w, "water");
        w.draw(p, 1, 1_000_000);
        let bytes = w.save();
        let mut back = wells_with(9);
        back.load(&bytes).unwrap();
        assert_eq!(back.save(), bytes);
    }
}
