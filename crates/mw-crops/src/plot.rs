use crate::growth::{Growth, Phase};
use crate::{nutrient_per_stage, CropDef, CropTable, Traits};
use mw_genome::{Climate, EnvMiss};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Soil {
    pub nutrient: u32,
}
impl Soil {
    pub fn feed_quarter(&mut self) {
        self.nutrient = self.nutrient.saturating_add(25).min(100);
    }
    pub fn tend(&mut self, fert_micro: &mut u32) -> bool {
        if self.nutrient >= 25 || *fert_micro < 30 {
            return false;
        }
        *fert_micro -= 30;
        self.feed_quarter();
        true
    }
}

pub struct PlotEnv<'a> {
    pub climate: Climate,
    pub watered: bool,
    pub below2: Option<&'a str>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Substrate(String),
    Climate(Vec<EnvMiss>),
    Dry,
    Nutrient { need: u32, have: u32 },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlotEvent {
    Harvest {
        at_ms: u64,
        items: u32,
        discarded: u64,
    },
    Blocked {
        at_ms: u64,
        why: Block,
    },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlotState {
    Growing { stage: u8, due_ms: u64 },
    Mature,
    Blocked(Block),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plot {
    pub(crate) growth: Growth,
    pub(crate) blocked: Option<Block>,
}

impl Plot {
    pub fn plant(crop: u16, traits: Traits, now_ms: u64) -> Self {
        Self {
            growth: Growth::new(crop, traits, now_ms),
            blocked: None,
        }
    }
    pub fn state(&self) -> PlotState {
        if let Some(why) = &self.blocked {
            return PlotState::Blocked(why.clone());
        }
        if self.growth.phase == Phase::Ripe {
            return PlotState::Mature;
        }
        PlotState::Growing {
            stage: self.growth.stage,
            due_ms: self.growth.at,
        }
    }
    pub fn remainder(&self) -> u32 {
        self.growth.acc.rem
    }

    fn start(
        &mut self,
        at: u64,
        def: &CropDef,
        soil: &mut Soil,
        env: &PlotEnv,
        pacing: u32,
    ) -> Result<(), Block> {
        let g = &mut self.growth;
        if g.stage == 1 {
            if let Some(id) = &def.substrate {
                if env.below2 != Some(id.as_str()) {
                    return Err(Block::Substrate(id.clone()));
                }
            }
        }
        g.climate(def, env.climate).map_err(Block::Climate)?;
        if !env.watered {
            return Err(Block::Dry);
        }
        let need = nutrient_per_stage(g.traits.growth);
        if soil.nutrient < need {
            return Err(Block::Nutrient {
                need,
                have: soil.nutrient,
            });
        }
        soil.nutrient -= need;
        g.begin(def, at, pacing);
        self.blocked = None;
        Ok(())
    }

    fn reap(&mut self, def: &CropDef, at_ms: u64) -> PlotEvent {
        let payout = self.growth.reap(def, 1);
        PlotEvent::Harvest {
            at_ms,
            items: payout.items,
            discarded: payout.discarded,
        }
    }

    pub fn advance_to(
        &mut self,
        now_ms: u64,
        t: &CropTable,
        soil: &mut Soil,
        env: &PlotEnv,
        pacing_percent: u32,
        auto_harvest: bool,
    ) -> Vec<PlotEvent> {
        let mut events = Vec::new();
        let def = &t.defs[self.growth.crop as usize];
        while self.growth.at <= now_ms && self.growth.phase != Phase::Beyond {
            let retry = self.blocked.is_some() || self.growth.phase == Phase::Ripe;
            let at_ms = if retry { now_ms } else { self.growth.at };
            self.growth.complete(def);
            if self.growth.phase == Phase::Ripe {
                if !auto_harvest {
                    break;
                }
                events.push(self.reap(def, at_ms));
            }
            if let Err(why) = self.start(at_ms, def, soil, env, pacing_percent) {
                if self.blocked.as_ref() != Some(&why) {
                    events.push(PlotEvent::Blocked {
                        at_ms,
                        why: why.clone(),
                    });
                    self.growth.at = at_ms;
                    self.blocked = Some(why);
                }
                break;
            }
        }
        events
    }

    pub fn harvest(
        &mut self,
        now_ms: u64,
        t: &CropTable,
        soil: &mut Soil,
        env: &PlotEnv,
        pacing_percent: u32,
    ) -> Option<PlotEvent> {
        if self.growth.phase != Phase::Ripe || self.growth.at > now_ms {
            return None;
        }
        let def = &t.defs[self.growth.crop as usize];
        let event = self.reap(def, now_ms);
        self.growth.at = now_ms;
        self.blocked = self.start(now_ms, def, soil, env, pacing_percent).err();
        Some(event)
    }
}
