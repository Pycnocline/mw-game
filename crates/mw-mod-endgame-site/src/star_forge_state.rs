//! 单台熔炉状态的存读。

use crate::star_forge_row::{Row, RECIPE};
use crate::star_forge_save::{Reader, Writer};
use mw_endgame::star_core::CoreSaved;
use mw_endgame::star_forge::{Bay, Chamber, Order};
use std::collections::BTreeMap;

const BAYS: [Bay; 3] = [Bay::Smelt, Bay::Melt, Bay::Plasma];

impl Row {
    pub fn snapshot(&self) -> Vec<u8> {
        let mut w = Writer::default();
        let core = self.forge.core.save();
        w.u64(u64::from(core.lit));
        w.u64(u64::from(core.level));
        for v in [core.stock, core.acc, core.burned, core.batches] {
            w.u64(v);
        }
        w.u64(self.turn);
        w.u64(self.forge.chambers.len() as u64);
        for (c, &(slot, made)) in self.forge.chambers.iter().zip(&self.slots) {
            let kind = BAYS.iter().position(|&b| b == c.bay).unwrap_or(0);
            w.u64(u64::from(slot));
            w.u64(kind as u64);
            w.u64(u64::from(made));
            let order = c.order.as_ref();
            w.u64(order.map_or(0, |o| u64::from(o.waiting)));
            w.u64(order.map_or(0, |o| o.running.len() as u64));
            for &left in order.iter().flat_map(|o| &o.running) {
                w.u64(u64::from(left));
            }
        }
        w.u64(self.owed.len() as u64);
        for (&item, &n) in &self.owed {
            w.u64(u64::from(item));
            w.u64(n);
        }
        w.u64(self.owed_ml.len() as u64);
        for (&(out, fluid), &ml) in &self.owed_ml {
            w.u64(u64::from(out));
            w.u64(u64::from(fluid));
            w.u64(ml);
        }
        w.0
    }

    /// 读回 [`Self::snapshot`]。失败时本台保持原样。
    pub fn restore(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut r = Reader(bytes);
        let core = CoreSaved {
            lit: r.u64()? != 0,
            level: r.u64()? as u8,
            stock: r.u64()?,
            acc: r.u64()?,
            burned: r.u64()?,
            batches: r.u64()?,
        };
        let turn = r.u64()?;
        let mut chambers = Vec::new();
        let mut slots = Vec::new();
        for _ in 0..r.u64()? {
            let slot = r.u64()? as u8;
            let bay = *BAYS.get(r.u64()? as usize).ok_or("未知的舱种类")?;
            slots.push((slot, r.u64()? as u32));
            let waiting = r.u64()? as u32;
            let mut running = Vec::new();
            for _ in 0..r.u64()? {
                running.push(r.u64()? as u32);
            }
            let order = Some(Order {
                recipe: RECIPE,
                waiting,
                running,
                done: 0,
            });
            chambers.push(Chamber { bay, order });
        }
        let mut owed = BTreeMap::new();
        for _ in 0..r.u64()? {
            owed.insert(r.u64()? as u32, r.u64()?);
        }
        let mut owed_ml = BTreeMap::new();
        for _ in 0..r.u64()? {
            owed_ml.insert((r.u64()? as u8, r.u64()? as u32), r.u64()?);
        }
        self.forge.core.load(core);
        self.forge.chambers = chambers;
        self.slots = slots;
        self.turn = turn;
        self.owed = owed;
        self.owed_ml = owed_ml;
        Ok(())
    }
}
