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
    /// 最近已经开始的生长阶段。下一阶段因缺水等原因尚未开始时仍显示上一阶段。
    pub fn started_stage(&self) -> u8 {
        self.growth
            .stage
            .saturating_sub(u8::from(self.blocked.is_some()))
            .max(1)
    }

    /// 作物在表中的编号。
    pub fn crop(&self) -> u16 {
        self.growth.crop
    }
    /// 种下时的性状。
    pub fn traits(&self) -> Traits {
        self.growth.traits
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

    /// 手动收获的地块按雨水窗口追赶。回调返回该时刻是否有足量降雨以及
    /// 本次天气仍有效的最后一毫秒。固定灌溉、土壤和气候在本段内不变。
    pub fn advance_with_rain(
        &mut self,
        now_ms: u64,
        t: &CropTable,
        soil: &mut Soil,
        env: &PlotEnv<'_>,
        pacing_percent: u32,
        mut rain: impl FnMut(u64) -> (bool, u64),
    ) {
        let irrigated = env.watered;
        let mut at = self.growth.at;
        while at <= now_ms && !matches!(self.growth.phase, Phase::Ripe | Phase::Beyond) {
            let (wet, end) = if irrigated { (true, now_ms) } else { rain(at) };
            let env = PlotEnv {
                watered: wet,
                ..*env
            };
            let through = end.clamp(at, now_ms);
            // 已阻塞的地块按传入时刻重试，必须在窗口第一毫秒就能重新开长。
            if self.blocked.is_some() {
                self.advance_to(at, t, soil, &env, pacing_percent, false);
            }
            if self.blocked.is_none() {
                self.advance_to(through, t, soil, &env, pacing_percent, false);
            }
            // 沿用存档中的待检查时刻。换帧或重载都无需重放已确认的旱期。
            if self.blocked.is_some() {
                self.growth.at = through;
            }
            if through == now_ms {
                break;
            }
            at = (through + 1).max(self.growth.at);
        }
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
