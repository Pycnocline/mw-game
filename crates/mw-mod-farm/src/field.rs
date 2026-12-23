//! 按位置排序的露天田地。成熟亲本只参与水平相邻双杆架的杂交。
use crate::{FarmSystem, Pos};
use mw_crops::{try_cross, Mature, Plot, PlotEnv, PlotState, Soil, Traits, WildDef, WILD_TRAITS};
use mw_genome::{Climate, KeyedRoller, SiteView, Window};

/// 一块田地的作物、性状、养分和当前进度。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CropView {
    /// 作物方块名。
    pub id: String,
    /// 当前性状。
    pub traits: Traits,
    /// 土壤养分。
    pub nutrient: u32,
    /// 下一阶段截止时间、成熟或阻塞原因。
    pub state: PlotState,
    /// 最近已经开始的生长阶段，缺水停住时仍显示上一阶段。
    pub stage: u8,
}
#[derive(Clone)]
pub(super) struct Bed {
    pub plot: Plot,
    pub soil: Soil,
    pub crop: u16,
    pub traits: Traits,
    pub below: Option<String>,
}
impl Bed {
    pub fn new(now: u64, crop: u16, traits: Traits, below: Option<String>, soil: Soil) -> Self {
        Self {
            plot: Plot::plant(crop, traits, now),
            soil,
            crop,
            traits,
            below,
        }
    }
}
pub(super) fn wild(i: usize) -> WildDef {
    let (id, regen_ms, amount) = [
        ("base:wild_berry_bush", 600_000, 3),
        ("base:wild_fiber_grass", 900_000, 2),
    ][i];
    WildDef {
        id: id.into(),
        regen_ms,
        amount,
        window: Window {
            temp: 2,
            temp_tol: 2,
            humid: 1,
            humid_tol: 1,
        },
    }
}

/// 某块地的杂交取样视图：气候取自该位置。
pub(super) struct Here(pub(super) Climate);
impl SiteView for Here {
    fn climate(&self) -> Climate {
        self.0
    }
    fn block_within(&self, _: &str, _: u8) -> bool {
        false
    }
    fn fluid_micro(&self, _: &str) -> u32 {
        0
    }
    fn region(&self) -> &str {
        "base:farmland"
    }
}
impl FarmSystem {
    /// 该位置的基础气候：有宿主现场时按位置取，否则用全局气候。
    pub(super) fn climate_at(&self, pos: Pos) -> Climate {
        self.site.as_ref().map_or(self.climate, |s| s.climate(pos))
    }
    /// 手动收获时该位置此刻是否有水：灌溉或降雨任一即可。
    pub(super) fn wet_now(&self, pos: Pos) -> bool {
        match &self.site {
            Some(s) => s.irrigated(pos, self.now).0 || s.raining(pos, self.now).0,
            None => self.watered,
        }
    }
    pub(super) fn grow_in(&mut self, now: u64, dt_ms: u64, active: Option<&dyn Fn(Pos) -> bool>) {
        let site = self.site.clone();
        for (&pos, bed) in &mut self.plots {
            if active.is_some_and(|keep| !keep(pos)) {
                bed.plot.defer_by(dt_ms);
                continue;
            }
            if site.as_ref().is_some_and(|s| !s.ready(pos)) {
                continue;
            }
            let mut env = PlotEnv {
                climate: site.as_ref().map_or(self.climate, |s| s.climate(pos)),
                watered: self.watered,
                below2: bed.below.as_deref(),
            };
            let Some(site) = &site else {
                bed.plot
                    .advance_to(now, &self.crops, &mut bed.soil, &env, 100, false);
                continue;
            };
            // 灌溉与降雨按各自的有效区间合并成一串半开窗口，窗口内状态恒定。
            env.watered = false;
            bed.plot.advance_field(
                now,
                &self.crops,
                &mut bed.soil,
                &env,
                site.lit(pos),
                |at| {
                    let (irrigated, until) = site.irrigated(pos, at);
                    if irrigated {
                        return (true, until);
                    }
                    let (rain, end) = site.raining(pos, at);
                    (rain, end.min(until))
                },
                |stage, at| site.stage_pacing(pos, stage, at),
            );
        }
    }
    pub(super) fn cross_in(&mut self, now: u64, dt_ms: u64, active: Option<&dyn Fn(Pos) -> bool>) {
        if dt_ms > 0 {
            if let Some(keep) = active {
                for (&pos, due) in &mut self.sticks {
                    if !keep(pos) {
                        *due = due.saturating_add(dt_ms);
                    }
                }
            }
        }
        let due: Vec<_> = self
            .sticks
            .iter()
            .filter(|(&pos, t)| **t <= now && active.is_none_or(|keep| keep(pos)))
            .map(|(&k, _)| k)
            .collect();
        for pos in due {
            let nb = self
                .plots
                .iter()
                .filter(|(&at, p)| at.adjacent(pos) && p.plot.state() == PlotState::Mature)
                .map(|(&at, p)| Mature {
                    pos_id: at.subject(),
                    crop: p.crop,
                    traits: p.traits,
                })
                .collect::<Vec<_>>();
            let mut rng = KeyedRoller {
                seed: self.seed,
                subject: u64::from(pos.subject()),
                event: now,
            };
            let here = Here(self.climate_at(pos));
            if let Some(child) = try_cross(&self.crops, &nb, &here, &mut rng) {
                let soil = self.tilled.remove(&pos).unwrap_or(Soil { nutrient: 100 });
                self.plots
                    .insert(pos, Bed::new(now, child.crop, child.traits, None, soil));
                self.sticks.remove(&pos);
            } else {
                self.sticks.insert(pos, now.saturating_add(30_000));
            }
        }
    }
    pub(super) fn plant(
        &mut self,
        pos: Pos,
        crop: u16,
        below: Option<String>,
    ) -> Result<(), String> {
        self.plant_with(pos, crop, WILD_TRAITS, below)
    }
    pub(super) fn plant_with(
        &mut self,
        pos: Pos,
        crop: u16,
        traits: Traits,
        below: Option<String>,
    ) -> Result<(), String> {
        self.empty(pos)?;
        let soil = self.tilled.remove(&pos).unwrap_or(Soil { nutrient: 100 });
        self.plots
            .insert(pos, Bed::new(self.now, crop, traits, below, soil));
        Ok(())
    }
    pub(super) fn empty(&self, pos: Pos) -> Result<(), String> {
        if self.plots.contains_key(&pos) || self.sticks.contains_key(&pos) {
            Err("农田已占用".into())
        } else {
            Ok(())
        }
    }
    pub(super) fn boost_plot(
        &mut self,
        pos: Pos,
        now: u64,
        advance_stage: bool,
    ) -> mw_crops::CompostResult {
        let Some(bed) = self.plots.get_mut(&pos) else {
            return mw_crops::CompostResult::NotApplicable;
        };
        bed.plot
            .apply_compost_boost(now, &self.crops, advance_stage)
    }
}
