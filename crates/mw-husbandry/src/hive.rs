use crate::{BeeRules, BeeStats, Mods, Product};
use mw_genome::{Accum, EnvMiss, Genome, Payout, Schema, SiteView, Space};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Queen {
    pub genome: Genome,
    pub mate: Genome,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Newborn {
    pub princess: Option<Genome>,
    pub drones: Vec<Genome>,
    pub fluid_used: Vec<(String, u32)>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stall {
    NoQueen,
    Power { have: u32, need: u32 },
    Env(Vec<EnvMiss>),
    Space(Vec<(String, u32)>),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HiveEvent {
    CycleDone {
        at_ms: u64,
        produced: Vec<(String, u32)>,
        discarded: Vec<(String, u64)>,
    },
    QueenDied {
        at_ms: u64,
        newborn: Newborn,
    },
    Stalled {
        at_ms: u64,
        why: Stall,
    },
}
pub trait HiveIo {
    fn power_w(&self) -> u32;
    fn space(&self) -> &dyn Space;
    fn site(&self) -> &dyn SiteView;
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HiveReport {
    pub events: Vec<HiveEvent>,
    pub power_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Hive {
    pub(crate) id: u64,
    pub(crate) seed: u64,
    pub(crate) industrial: bool,
    pub(crate) mods: Mods,
    pub(crate) active: Option<(Queen, Schema)>,
    pub(crate) life: u32,
    pub(crate) at: u64,
    pub(crate) running: bool,
    pub(crate) progress: u32,
    pub(crate) accs: BTreeMap<String, Accum>,
    pub(crate) births: u64,
    pub(crate) stalled: bool,
}

fn payout(acc: &mut Accum, p: &Product, percent: u32) -> Payout {
    if let Some(cap) = p.cap_items {
        acc.add_capped(p.rate_milli, percent, cap)
    } else {
        Payout {
            items: acc.add(p.rate_milli, percent, 1),
            discarded: 0,
        }
    }
}

impl Hive {
    pub fn wood(id: u64, seed: u64) -> Self {
        Self {
            id,
            seed,
            ..Self::default()
        }
    }
    pub fn industrial(id: u64, seed: u64, m: Mods) -> Result<Self, String> {
        m.validate()?;
        Ok(Self {
            industrial: true,
            mods: m,
            ..Self::wood(id, seed)
        })
    }
    pub fn insert_queen(&mut self, q: Queen, r: &BeeRules) -> Result<(), String> {
        if self.active.is_some() {
            return Err("queen already present".into());
        }
        for g in [&q.genome, &q.mate] {
            g.validate(&r.schema)
                .map_err(|e| format!("invalid bee {e:?}"))?;
        }
        self.life = r.stats(&q.genome).life_cycles * if self.mods.life { 2 } else { 1 };
        self.active = Some((q, r.schema.clone()));
        self.stalled = false;
        Ok(())
    }
    pub fn take_queen(&mut self) -> Option<Queen> {
        self.life = 0;
        self.running = false;
        self.progress = 0;
        self.stalled = false;
        self.active.take().map(|(q, _)| q)
    }
    /// 在位蜂王的剩余寿命增减若干周期，有蜂王时至少留 1 个周期。
    pub fn adjust_life(&mut self, delta: i32) {
        if self.active.is_some() {
            let n = (i64::from(self.life) + i64::from(delta)).max(1);
            self.life = u32::try_from(n).unwrap_or(u32::MAX);
        }
    }
    /// 在位蜂王。
    pub fn queen(&self) -> Option<&Queen> {
        self.active.as_ref().map(|(q, _)| q)
    }
    pub fn life_left(&self) -> u32 {
        self.life
    }
    pub fn progress_ms(&self) -> u32 {
        self.progress
    }
    pub fn remainder(&self, item: &str) -> u32 {
        self.accs.get(item).map_or(0, |a| a.rem)
    }

    fn check(&self, r: &BeeRules, io: &dyn HiveIo, need: u32) -> Result<BeeStats, Stall> {
        let (q, _) = self.active.as_ref().ok_or(Stall::NoQueen)?;
        if need != 0 {
            let have = io.power_w();
            if have < need {
                return Err(Stall::Power { have, need });
            }
        }
        let stats = r.stats(&q.genome);
        if !self.running {
            let climate = io.site().climate().shifted(self.mods.temp, self.mods.humid);
            stats.window.check(climate).map_err(Stall::Env)?;
            let mut output = Vec::new();
            let percent = stats.work_percent + self.mods.bonus_percent();
            for p in &r.species[stats.species].products {
                let mut copy = self.accs.get(&p.item).copied().unwrap_or_default();
                let n = payout(&mut copy, p, percent).items;
                if n > 0 {
                    output.push((p.item.as_str(), n));
                }
            }
            if self.life == 1 {
                if !self.mods.looped {
                    output.push(("base:bee_princess", 1));
                }
                let n = stats.drones - u32::from(self.mods.looped);
                if n > 0 {
                    output.push(("base:bee_drone", n));
                }
            }
            let short = io.space().short_by(&output);
            if !short.is_empty() {
                return Err(Stall::Space(short));
            }
        }
        Ok(stats)
    }

    fn complete(
        &mut self,
        r: &BeeRules,
        stats: BeeStats,
        site: &dyn SiteView,
        events: &mut Vec<HiveEvent>,
    ) {
        self.running = false;
        self.progress = 0;
        self.life -= 1;
        let mut produced = Vec::new();
        let mut discarded = Vec::new();
        for p in &r.species[stats.species].products {
            let acc = self.accs.entry(p.item.clone()).or_default();
            let got = payout(acc, p, stats.work_percent + self.mods.bonus_percent());
            if got.items > 0 {
                produced.push((p.item.clone(), got.items));
            }
            if got.discarded > 0 {
                discarded.push((p.item.clone(), got.discarded));
            }
        }
        events.push(HiveEvent::CycleDone {
            at_ms: self.at,
            produced,
            discarded,
        });
        if self.life == 0 {
            let newborn = self.replace(r, site, stats.drones);
            events.push(HiveEvent::QueenDied {
                at_ms: self.at,
                newborn,
            });
        }
    }

    pub fn advance_to(&mut self, now_ms: u64, r: &BeeRules, io: &dyn HiveIo) -> HiveReport {
        let mut report = HiveReport::default();
        let power = if self.industrial {
            self.mods.power_w()
        } else {
            0
        };
        while self.at <= now_ms {
            let stats = match self.check(r, io, power) {
                Ok(s) => s,
                Err(why) => {
                    if !self.stalled {
                        report.events.push(HiveEvent::Stalled {
                            at_ms: self.at,
                            why,
                        });
                    }
                    self.at = now_ms;
                    self.stalled = true;
                    break;
                }
            };
            if self.stalled {
                self.at = now_ms;
            }
            self.stalled = false;
            self.running = true;
            if self.at == now_ms {
                break;
            }
            let elapsed =
                (now_ms - self.at).min(u64::from(r.cycle_ms.saturating_sub(self.progress)));
            self.at += elapsed;
            self.progress += elapsed as u32;
            report.power_ms = report.power_ms.saturating_add(elapsed * u64::from(power));
            if self.progress < r.cycle_ms {
                break;
            }
            self.complete(r, stats, io.site(), &mut report.events);
        }
        report
    }
}
