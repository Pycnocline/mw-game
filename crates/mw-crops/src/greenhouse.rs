use crate::growth::{Growth, Phase};
use crate::{nutrient_per_stage, CropDef, CropTable, Traits};
use mw_genome::{Climate, EnvMiss, Space};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GhStock {
    pub fertilizer: u32,
    pub water_micro: u32,
    /// 暖房用的温水（毫升）。没有也能种，只是长得慢。
    pub warm_ml: u32,
}
/// 一株作物每个阶段暖房要用的温水（毫升）。待平衡。
pub const WARM_ML_PER_STAGE: u32 = 250;
/// 暖着的阶段时长是平时的百分之几。待平衡。
pub const WARM_PACING_PERCENT: u32 = 80;

impl GhStock {
    /// 一个 `count` 株的槽要开始新阶段：温水够整槽用就用掉，返回这一阶段的时长百分数。
    fn warm(&mut self, count: u8, pacing_percent: u32) -> u32 {
        let need = u32::from(count) * WARM_ML_PER_STAGE;
        if self.warm_ml < need {
            return pacing_percent;
        }
        self.warm_ml -= need;
        pacing_percent * WARM_PACING_PERCENT / 100
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GhBlock {
    Substrate(String),
    Climate(Vec<EnvMiss>),
    Water { missing: u32 },
    Nutrient { need: u32, have: u32 },
    Output(Vec<(String, u32)>),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GhEvent {
    Harvest {
        slot: usize,
        at_ms: u64,
        items: u32,
    },
    Blocked {
        slot: usize,
        at_ms: u64,
        why: GhBlock,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Slot {
    pub growth: Growth,
    pub count: u8,
    pub substrate: Option<String>,
    pub blocked: Option<GhBlock>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Greenhouse {
    pub(crate) tier: u8,
    pub(crate) slots: Vec<Option<Slot>>,
    pub(crate) shift: (i8, i8),
    pub(crate) pool: u32,
}

impl Slot {
    fn start(
        &self,
        def: &CropDef,
        c: Climate,
        stock: &mut GhStock,
        pool: &mut u32,
    ) -> Result<(), GhBlock> {
        if self.growth.stage == 1 {
            if let Some(id) = &def.substrate {
                if self.substrate.as_ref() != Some(id) {
                    return Err(GhBlock::Substrate(id.clone()));
                }
            }
        }
        self.growth.climate(def, c).map_err(GhBlock::Climate)?;
        let water = u32::from(self.count) * 10;
        if stock.water_micro < water {
            return Err(GhBlock::Water {
                missing: water - stock.water_micro,
            });
        }
        let need = u32::from(self.count) * nutrient_per_stage(self.growth.traits.growth);
        let fertilizer = need.saturating_sub(*pool).div_ceil(100);
        if stock.fertilizer < fertilizer {
            return Err(GhBlock::Nutrient {
                need,
                have: *pool + 100 * stock.fertilizer,
            });
        }
        stock.water_micro -= water;
        stock.fertilizer -= fertilizer;
        *pool = *pool + 100 * fertilizer - need;
        Ok(())
    }
    fn harvest(&mut self, def: &CropDef, bonus: u32, out: &dyn Space) -> Result<u32, GhBlock> {
        let mut preview = self.growth.clone();
        let items = preview.reap_bonus(def, self.count, bonus).items;
        let shortage = out.short_by(&[(&def.produce, items)]);
        if !shortage.is_empty() {
            return Err(GhBlock::Output(shortage));
        }
        self.growth = preview;
        Ok(items)
    }
}

impl Greenhouse {
    pub fn new(tier: u8) -> Self {
        let n = match tier {
            3 => 8,
            4 => 32,
            _ => panic!("greenhouse tier must be 3 or 4"),
        };
        Self {
            tier,
            slots: vec![None; n],
            shift: (0, 0),
            pool: 0,
        }
    }
    pub fn set_slot(
        &mut self,
        i: usize,
        crop: u16,
        traits: Traits,
        count: u8,
        now_ms: u64,
    ) -> Result<(), String> {
        if !(1..=64).contains(&count) || !traits.valid() || crop > 255 {
            return Err("invalid planting".into());
        }
        let slot = self.slots.get_mut(i).ok_or("invalid slot")?;
        if slot.as_ref().is_some_and(|s| s.growth.phase == Phase::Ripe) {
            return Err("harvest pending".into());
        }
        let mut growth = Growth::new(crop, traits, now_ms);
        let mut substrate = None;
        if let Some(old) = slot.take() {
            if old.growth.crop == crop {
                growth.acc = old.growth.acc;
            }
            substrate = old.substrate;
        }
        *slot = Some(Slot {
            growth,
            count,
            substrate,
            blocked: None,
        });
        Ok(())
    }
    pub fn set_substrate(&mut self, i: usize, block: Option<&str>) -> Result<(), String> {
        let slot = self
            .slots
            .get_mut(i)
            .and_then(Option::as_mut)
            .ok_or("no planting")?;
        slot.substrate = block.map(str::to_owned);
        Ok(())
    }
    pub fn set_shift(&mut self, dt: i8, dh: i8) -> Result<(), String> {
        if dt.unsigned_abs().max(dh.unsigned_abs()) > self.tier - 2 {
            return Err("shift outside tier".into());
        }
        self.shift = (dt, dh);
        Ok(())
    }
    pub fn power_w(&self) -> u32 {
        let steps = self.shift.0.unsigned_abs() + self.shift.1.unsigned_abs();
        32 + 2 * self.slots.iter().flatten().count() as u32 + 8 * u32::from(steps)
    }
    /// 当前气候平移（温度，湿度）。
    pub fn shift(&self) -> (i8, i8) {
        self.shift
    }
    /// 控制器档位：3 档 8 槽，4 档 32 槽。
    pub fn tier(&self) -> u8 {
        self.tier
    }
    pub fn pool(&self) -> u32 {
        self.pool
    }
    pub fn remainder(&self, i: usize) -> Option<u32> {
        Some(self.slots.get(i)?.as_ref()?.growth.acc.rem)
    }

    // Resolve the oldest deadline first. Slot index breaks ties over the shared pool.
    fn next(&self, now: u64, paused: u32) -> Option<(u64, usize)> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, entry)| {
                let slot = entry.as_ref()?;
                if paused & (1 << i) != 0
                    || slot.growth.at > now
                    || slot.growth.phase == Phase::Beyond
                {
                    return None;
                }
                Some((
                    if slot.blocked.is_some() {
                        now
                    } else {
                        slot.growth.at
                    },
                    i,
                ))
            })
            .min()
    }
    pub fn advance_to(
        &mut self,
        now_ms: u64,
        base: Climate,
        stock: &mut GhStock,
        t: &CropTable,
        pacing_percent: u32,
        out: &dyn Space,
    ) -> Vec<GhEvent> {
        self.advance_with_bonus(now_ms, base, stock, t, pacing_percent, 0, out)
    }
    /// 同 [`Self::advance_to`]，收获工效另加 `yield_bonus_points` 个百分点（收获模块用）。
    /// 节奏与加成只影响此后结算的收获和新开始的阶段，宿主应先按旧设置结算到当前时刻再改设置。
    #[allow(clippy::too_many_arguments)]
    pub fn advance_with_bonus(
        &mut self,
        now_ms: u64,
        base: Climate,
        stock: &mut GhStock,
        t: &CropTable,
        pacing_percent: u32,
        yield_bonus_points: u32,
        out: &dyn Space,
    ) -> Vec<GhEvent> {
        let c = base.shifted(self.shift.0, self.shift.1);
        let mut events = Vec::new();
        let mut paused = 0;
        while let Some((at_ms, slot)) = self.next(now_ms, paused) {
            let s = self.slots[slot].as_mut().unwrap();
            let def = &t.defs[s.growth.crop as usize];
            s.growth.complete(def);
            let result = (|| {
                if s.growth.phase == Phase::Ripe {
                    let items = s.harvest(def, yield_bonus_points, out)?;
                    s.blocked = None;
                    events.push(GhEvent::Harvest { slot, at_ms, items });
                }
                s.start(def, c, stock, &mut self.pool)?;
                let pace = stock.warm(s.count, pacing_percent);
                s.growth.begin(def, at_ms, pace);
                Ok::<_, GhBlock>(())
            })();
            if let Err(why) = result {
                // Only emit the transition into a stall. Another slot using up
                // stock must not change this record just because time was sliced.
                if s.blocked.is_none() {
                    events.push(GhEvent::Blocked {
                        slot,
                        at_ms,
                        why: why.clone(),
                    });
                    s.growth.at = at_ms;
                    s.blocked = Some(why);
                }
                paused |= 1 << slot;
            } else {
                s.blocked = None;
            }
        }
        events
    }
}
