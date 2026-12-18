use mw_genome::{Accum, Space};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drop {
    pub item: String,
    pub rate_milli: u32,
    pub simulable: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Archive {
    pub id: String,
    pub drops: Vec<Drop>,
}
impl Archive {
    pub fn unsimulable(&self) -> Vec<&str> {
        self.drops
            .iter()
            .filter(|d| !d.simulable)
            .map(|d| d.item.as_str())
            .collect()
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PodDef {
    pub cycle_ms: u64,
    pub power_w: u32,
    pub medium_item: String,
    pub medium_micro: u32,
}
pub trait PodIo {
    fn power_w(&self) -> u32;
    fn space(&self) -> &dyn Space;
    fn take_medium(&mut self, item: &str, micro: u32) -> bool;
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PodStall {
    NoArchive,
    Power { have: u32, need: u32 },
    Medium { item: String, missing_micro: u32 },
    Space(Vec<(String, u32)>),
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PodReport {
    pub produced: Vec<(String, u32)>,
    pub power_ms: u64,
    pub stall: Option<PodStall>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pod {
    pub(crate) archive: Option<String>,
    // A successful take reserves this cycle even when there is no output space.
    pub(crate) paid: Option<String>,
    pub(crate) running: bool,
    pub(crate) at: u64,
    pub(crate) progress: u64,
    pub(crate) accs: BTreeMap<String, Accum>,
}
impl Pod {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_archive(&mut self, a: Option<String>) {
        self.archive = a;
    }
    pub fn remainder(&self, item: &str) -> u32 {
        self.accs.get(item).map_or(0, |a| a.rem)
    }
    fn prepare<'a>(
        &mut self,
        def: &PodDef,
        archives: &'a [Archive],
        io: &mut dyn PodIo,
    ) -> Result<&'a Archive, PodStall> {
        let id = self
            .paid
            .as_ref()
            .or(self.archive.as_ref())
            .ok_or(PodStall::NoArchive)?;
        let a = archives
            .iter()
            .find(|a| &a.id == id)
            .ok_or(PodStall::NoArchive)?;
        let have = io.power_w();
        if have < def.power_w {
            return Err(PodStall::Power {
                have,
                need: def.power_w,
            });
        }
        if self.running {
            return Ok(a);
        }
        if self.paid.is_none() {
            if !io.take_medium(&def.medium_item, def.medium_micro) {
                return Err(PodStall::Medium {
                    item: def.medium_item.clone(),
                    missing_micro: def.medium_micro,
                });
            }
            self.paid = Some(a.id.clone());
        }
        let need: Vec<_> =
            a.drops
                .iter()
                .filter(|d| d.simulable)
                .filter_map(|d| {
                    let n = self.accs.get(&d.item).copied().unwrap_or_default().peek(
                        d.rate_milli,
                        100,
                        1,
                    );
                    (n > 0).then_some((d.item.as_str(), n))
                })
                .collect();
        let short = io.space().short_by(&need);
        if !short.is_empty() {
            return Err(PodStall::Space(short));
        }
        self.running = true;
        Ok(a)
    }
    pub fn advance_to(
        &mut self,
        now_ms: u64,
        def: &PodDef,
        archives: &[Archive],
        io: &mut dyn PodIo,
    ) -> PodReport {
        let mut report = PodReport::default();
        // Do not pay for the next cycle at a boundary with no elapsed time.
        while self.at < now_ms {
            let a = match self.prepare(def, archives, io) {
                Ok(a) => a,
                Err(why) => {
                    self.at = now_ms;
                    report.stall = Some(why);
                    break;
                }
            };
            let duration = def.cycle_ms.max(1);
            let delta = (now_ms - self.at).min(duration.saturating_sub(self.progress));
            self.progress += delta;
            self.at += delta;
            report.power_ms = report
                .power_ms
                .saturating_add(delta.saturating_mul(u64::from(def.power_w)));
            if self.progress >= duration {
                for drop in a.drops.iter().filter(|d| d.simulable) {
                    let n = self.accs.entry(drop.item.clone()).or_default().add(
                        drop.rate_milli,
                        100,
                        1,
                    );
                    if n == 0 {
                        continue;
                    }
                    if let Some((_, total)) =
                        report.produced.iter_mut().find(|(id, _)| id == &drop.item)
                    {
                        *total = total.saturating_add(n);
                    } else {
                        report.produced.push((drop.item.clone(), n));
                    }
                }
                self.progress = 0;
                self.paid = None;
                self.running = false;
            }
        }
        report
    }
}
