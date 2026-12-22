//! 用熔炉：备燃料、放料、等烧完、取出来。

use crate::bot::{Bot, Stuck};
use crate::diary::Doing;
use crate::make::boxed;
use mw_play::{FURNACE_FUEL_SLOT, FURNACE_OUTPUT_SLOT};
use mw_world::BlockPos;

impl Bot {
    /// 烧 `lots` 份。燃料按烧制时长备够。
    pub(crate) fn smelt(
        &mut self,
        inputs: &[(String, u32)],
        lots: u32,
        secs: f64,
        depth: u32,
    ) -> Result<(), Stuck> {
        let at = self.station("furnace", depth)?;
        let (fuel, need) = self.fuel(secs * f64::from(lots), depth)?;
        self.keep(&fuel, need);
        let run = self.burn(at, inputs, lots, secs, (&fuel, need));
        self.release(&fuel, need);
        run
    }

    fn burn(
        &mut self,
        at: BlockPos,
        inputs: &[(String, u32)],
        lots: u32,
        secs: f64,
        fuel: (&str, u32),
    ) -> Result<(), Stuck> {
        self.open(at, |o| o.furnace.is_some())?;
        for (slot, (k, c)) in inputs.iter().enumerate() {
            self.load(at, slot, k, c * lots)?;
        }
        self.load(at, FURNACE_FUEL_SLOT, fuel.0, fuel.1)?;
        let was = std::mem::replace(&mut self.diary.doing, Doing::Wait);
        let mut left = secs * f64::from(lots) + 5.0;
        let mut out = 0;
        while left > 0.0 {
            self.wait(1.0);
            left -= 1.0;
            let now = self.game.furnace_at(at).map_or(0, |f| {
                let f = f.read().unwrap_or_else(|e| e.into_inner());
                if f.inputs.iter().all(Option::is_none) && f.active_recipe.is_none() {
                    left = 0.0;
                }
                f.output.map_or(0, |s| s.count)
            });
            out = out.max(now);
        }
        self.diary.doing = was;
        if out == 0 {
            return Err(format!("熔炉没烧出东西（{}）", inputs[0].0));
        }
        self.tidy()?;
        self.reach(at)?;
        for slot in [FURNACE_OUTPUT_SLOT, FURNACE_FUEL_SLOT, 0, 1] {
            let count = self.game.furnace_at(at).and_then(|f| {
                f.read()
                    .unwrap_or_else(|e| e.into_inner())
                    .slot(slot)
                    .map(|s| s.count)
            });
            if let Some(count) = count {
                self.click(boxed(at, 0, slot, count))?;
            }
        }
        Ok(())
    }

    /// 把 `n` 件放进容器的一格。
    fn load(&mut self, at: BlockPos, slot: usize, key: &str, n: u32) -> Result<(), Stuck> {
        let mut left = n;
        while left > 0 {
            let from = self
                .slot_of(key)
                .ok_or_else(|| format!("往炉里放时少了 {key}"))?;
            let there = self.inv.inv.get(from).map_or(0, |s| s.count).min(left);
            self.click_slot(from)?;
            self.click(boxed(at, 4, slot, there))?;
            if self.inv.cursor.0.is_some() {
                self.click_slot(from)?;
            }
            left -= there;
        }
        Ok(())
    }

    /// 选燃料：手里有煤用煤，其次木炭、木板，再没有就去挖煤，挖不到就用木头。
    fn fuel(&mut self, secs: f64, depth: u32) -> Result<(String, u32), Stuck> {
        let pieces = |key: &str| {
            mw_play::fuel_burn_ms(key).map(|ms| (secs * 1000.0 / ms as f64).ceil().max(1.0) as u32)
        };
        let all = [
            "coal",
            "charcoal",
            "log",
            "log_birch",
            "log_pine",
            "log_redwood",
            "plank",
        ];
        for k in all {
            if let Some(n) = pieces(k).filter(|&n| self.free(k) >= n) {
                return Ok((k.to_owned(), n));
            }
        }
        let mut why = String::new();
        for k in ["coal", "plank"] {
            let Some(n) = pieces(k) else { continue };
            // 找煤别耗太久，不行就烧木板。
            let old = self.deadline;
            if k == "coal" {
                self.deadline = old.min(self.diary.all.total() + 240.0);
            }
            let got = self.obtain(k, n, depth + 1);
            self.deadline = old;
            match got {
                Ok(()) => return Ok((k.to_owned(), n)),
                Err(e) => why = e,
            }
        }
        Err(format!("没有燃料：{why}"))
    }
}
