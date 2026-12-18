//! 按格号排序的露天田地。成熟亲本只参与相邻双杆架的杂交。
use crate::FarmSystem;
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
    pub fn new(now: u64, crop: u16, traits: Traits, below: Option<String>) -> Self {
        Self {
            plot: Plot::plant(crop, traits, now),
            soil: Soil { nutrient: 100 },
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

impl SiteView for FarmSystem {
    fn climate(&self) -> Climate {
        self.climate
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
    pub(super) fn grow(&mut self, now: u64) {
        for bed in self.plots.values_mut() {
            let env = PlotEnv {
                climate: self.climate,
                watered: self.watered,
                below2: bed.below.as_deref(),
            };
            bed.plot
                .advance_to(now, &self.crops, &mut bed.soil, &env, 100, false);
        }
    }
    pub(super) fn cross(&mut self, now: u64) {
        let due: Vec<_> = self
            .sticks
            .iter()
            .filter(|(_, t)| **t <= now)
            .map(|(&k, _)| k)
            .collect();
        for i in due {
            let nb = self
                .plots
                .iter()
                .filter(|(&pos, p)| {
                    (pos / 16).abs_diff(i / 16) + (pos % 16).abs_diff(i % 16) == 1
                        && p.plot.state() == PlotState::Mature
                })
                .map(|(&pos, p)| Mature {
                    pos_id: pos.into(),
                    crop: p.crop,
                    traits: p.traits,
                })
                .collect::<Vec<_>>();
            let mut rng = KeyedRoller {
                seed: self.seed,
                subject: u64::from(i),
                event: now,
            };
            if let Some(child) = try_cross(&self.crops, &nb, self, &mut rng) {
                self.plots
                    .insert(i, Bed::new(now, child.crop, child.traits, None));
                self.sticks.remove(&i);
            } else {
                self.sticks.insert(i, now.saturating_add(30_000));
            }
        }
    }
    pub(super) fn plant(
        &mut self,
        pos: u8,
        crop: u16,
        below: Option<String>,
    ) -> Result<(), String> {
        self.empty(pos)?;
        self.plots
            .insert(pos, Bed::new(self.now, crop, WILD_TRAITS, below));
        Ok(())
    }
    pub(super) fn empty(&self, pos: u8) -> Result<(), String> {
        if self.plots.contains_key(&pos) || self.sticks.contains_key(&pos) {
            Err("农田已占用".into())
        } else {
            Ok(())
        }
    }
}
