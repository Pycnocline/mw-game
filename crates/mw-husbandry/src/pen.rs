use mw_genome::{Accum, Space};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnimalDef {
    pub id: String,
    pub cycle_ms: u64,
    pub feed_item: String,
    pub feed_micro: u32,
    pub products: Vec<(String, u32)>,
    pub gestation_ms: u64,
    pub juvenile_ms: u64,
    pub cull: Vec<(String, u32)>,
}
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Trough(pub BTreeMap<String, u32>);
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PenErr {
    Full,
    NoPair,
    Feed { missing_micro: u32 },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PenEvent {
    Produced {
        at_ms: u64,
        item: String,
        n: u32,
    },
    Paused {
        at_ms: u64,
        species: u16,
        why: PenStall,
    },
    Born {
        at_ms: u64,
        species: u16,
    },
    Matured {
        at_ms: u64,
        species: u16,
    },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PenStall {
    Feed { missing_micro: u32 },
    Space(Vec<(String, u32)>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    Pregnant,
    Young,
    Ready,
    Running,
    Paused,
    Idle,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Resident {
    pub species: u16,
    pub phase: Phase,
    pub due: u64,
    pub accs: BTreeMap<String, Accum>,
}

mod resident;

/// Stable vector order is also the tie-breaker over a shared trough.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pen {
    pub(crate) cells: u32,
    pub(crate) animals: Vec<Resident>,
}

impl Pen {
    pub fn new(cells: u32) -> Self {
        Self {
            cells,
            animals: Vec::new(),
        }
    }
    pub fn resize(&mut self, cells: u32) {
        self.cells = cells.max(self.occupied() * 4);
    }
    pub fn capacity(&self) -> u32 {
        self.cells / 4
    }
    pub fn occupied(&self) -> u32 {
        self.animals.len() as u32
    }
    /// 栏内居民使用的最大物种下标，空栏为 `None`，用于核对存档物种表。
    pub fn max_species(&self) -> Option<u16> {
        self.animals.iter().map(|a| a.species).max()
    }
    pub fn adults(&self, species: u16) -> u32 {
        self.animals
            .iter()
            .filter(|a| a.species == species && a.adult())
            .count() as u32
    }
    fn add(&mut self, species: u16, due: u64, phase: Phase) {
        self.animals.push(Resident {
            species,
            due,
            phase,
            accs: BTreeMap::new(),
        });
    }
    pub fn add_adult(&mut self, species: u16, now_ms: u64) -> Result<(), PenErr> {
        if self.occupied() >= self.capacity() {
            return Err(PenErr::Full);
        }
        self.add(species, now_ms, Phase::Ready);
        Ok(())
    }
    pub fn start_breeding(
        &mut self,
        species: u16,
        now_ms: u64,
        defs: &[AnimalDef],
        t: &mut Trough,
    ) -> Result<(), PenErr> {
        if self.occupied() >= self.capacity() {
            return Err(PenErr::Full);
        }
        let pairs = self
            .animals
            .iter()
            .filter(|a| a.species == species && a.phase == Phase::Pregnant)
            .count() as u32;
        if self.adults(species) / 2 <= pairs {
            return Err(PenErr::NoPair);
        }
        let d = defs.get(species as usize).ok_or(PenErr::NoPair)?;
        let have = t.0.get(&d.feed_item).copied().unwrap_or(0);
        let needed = u64::from(d.feed_micro) * 2;
        if u64::from(have) < needed {
            return Err(PenErr::Feed {
                missing_micro: (needed - u64::from(have)).min(u64::from(u32::MAX)) as u32,
            });
        }
        *t.0.entry(d.feed_item.clone()).or_default() -= needed as u32;
        self.add(
            species,
            now_ms.saturating_add(d.gestation_ms),
            Phase::Pregnant,
        );
        Ok(())
    }

    pub fn advance_to(
        &mut self,
        now_ms: u64,
        defs: &[AnimalDef],
        t: &mut Trough,
        cycle_percent: u32,
        out: &dyn Space,
    ) -> Vec<PenEvent> {
        let mut events = Vec::new();
        let mut retry = vec![true; self.animals.len()];
        loop {
            let next = self
                .animals
                .iter()
                .enumerate()
                .filter_map(|(i, a)| {
                    if a.phase == Phase::Idle || a.due > now_ms || !retry[i] {
                        return None;
                    }
                    Some((
                        if a.phase == Phase::Paused {
                            now_ms
                        } else {
                            a.due
                        },
                        i,
                    ))
                })
                .min();
            let Some((at, i)) = next else { break };
            let a = &mut self.animals[i];
            let Some(d) = defs.get(a.species as usize) else {
                retry[i] = false;
                continue;
            };
            a.step(at, d, t, cycle_percent, out, &mut events);
            retry[i] = a.phase != Phase::Paused;
        }
        events
    }

    pub fn cull_to(&mut self, species: u16, keep: u32, defs: &[AnimalDef]) -> Vec<(String, u32)> {
        let Some(d) = defs.get(species as usize) else {
            return vec![];
        };
        let total = self.adults(species).saturating_sub(keep);
        if d.cull.is_empty() || total == 0 {
            return vec![];
        }
        let mut remaining = total;
        self.animals.retain(|a| {
            if remaining != 0 && a.species == species && a.adult() {
                remaining -= 1;
                false
            } else {
                true
            }
        });
        d.cull
            .iter()
            .map(|(name, n)| (name.clone(), n.saturating_mul(total)))
            .collect()
    }
}
