//! Ore processing rules of the industry core (group `industry-ore`): which tiers
//! each ore machine comes in, how the two by-products behave, and the
//! prospector's reach and detail per tier.
//!
//! Integer only and clock-free. Yield ratios of furnace, washer and separator are
//! not in the design yet and are not modelled; see the shard README.

use std::collections::BTreeMap;

/// The three ore machines of this group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OreMachine {
    /// Direct smelting of ore into ingots, leaving slag.
    Furnace,
    /// Washes crushed ore into powder and tailings.
    Washer,
    /// Recovers main, companion and trace products from tailings.
    Separator,
}

impl OreMachine {
    /// Lowest and highest tier the machine comes in.
    pub fn tiers(self) -> (u8, u8) {
        match self {
            Self::Furnace => (1, 3),
            Self::Washer => (1, 4),
            Self::Separator => (3, 6),
        }
    }

    /// Whether the machine exists at `tier`.
    pub fn has_tier(self, tier: u8) -> bool {
        let (lo, hi) = self.tiers();
        (lo..=hi).contains(&tier)
    }

    /// Block id at `tier`: the furnace at `t1` keeps the plain id, the rest end in `_tN`.
    pub fn block_id(self, tier: u8) -> Option<String> {
        if !self.has_tier(tier) {
            return None;
        }
        Some(match (self, tier) {
            (Self::Furnace, 1) => "base:furnace".to_owned(),
            (Self::Furnace, t) => format!("base:furnace_t{t}"),
            (Self::Washer, t) => format!("base:washer_t{t}"),
            (Self::Separator, t) => format!("base:separator_t{t}"),
        })
    }
}

/// The two by-products of ore processing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Byproduct {
    /// Declared loss of direct smelting.
    Slag,
    /// What crushing and washing did not recover.
    Tailings,
}

impl Byproduct {
    /// Slag cannot be recovered; tailings can be stored and recovered later.
    pub fn recoverable(self) -> bool {
        matches!(self, Self::Tailings)
    }

    /// Whether an order lists it on a line of its own (slag does).
    pub fn own_order_line(self) -> bool {
        matches!(self, Self::Slag)
    }
}

/// Why tailings could not be taken out of the store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotEnough {
    /// Tailings held.
    pub held: u64,
    /// Tailings asked for.
    pub wanted: u64,
}

/// Tailings kept for a later separator run. Each unit is either held here or
/// has been taken out; nothing is counted twice.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TailingsStore {
    held: u64,
}

impl TailingsStore {
    /// Puts `n` tailings aside.
    pub fn store(&mut self, n: u64) {
        self.held += n;
    }

    /// Takes `n` out for recovery, or fails and changes nothing.
    pub fn take(&mut self, n: u64) -> Result<(), NotEnough> {
        if n > self.held {
            return Err(NotEnough {
                held: self.held,
                wanted: n,
            });
        }
        self.held -= n;
        Ok(())
    }

    /// Tailings currently held.
    pub fn held(&self) -> u64 {
        self.held
    }
}

/// Block id of the outcrop that marks a deposit of `ore`.
pub fn outcrop_id(ore: &str) -> String {
    format!("base:outcrop_{ore}")
}

/// Prospector tier: sets reach and how much a scan shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Prospector {
    /// 48 blocks: position and main ore.
    T1,
    /// 96 blocks: adds the composition.
    T2,
    /// 160 blocks: adds remaining blocks and the root.
    T3,
}

impl Prospector {
    /// Scan radius in blocks.
    pub fn radius(self) -> i64 {
        match self {
            Self::T1 => 48,
            Self::T2 => 96,
            Self::T3 => 160,
        }
    }
}

/// A deposit as the world knows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deposit {
    /// Stable id.
    pub id: u32,
    /// Where it shows on the surface.
    pub pos: [i64; 3],
    /// Main ore key.
    pub main_ore: String,
    /// Companion and trace parts as (key, share).
    pub composition: Vec<(String, u32)>,
    /// Ore blocks left.
    pub remaining: u64,
    /// Deepest block of the deposit.
    pub root: [i64; 3],
}

/// What a scan wrote for one deposit; fields past the tier's detail stay `None`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapMark {
    /// Deposit id.
    pub id: u32,
    /// Position (tier 1 and up).
    pub pos: [i64; 3],
    /// Main ore (tier 1 and up).
    pub main_ore: String,
    /// Composition (tier 2 and up).
    pub composition: Option<Vec<(String, u32)>>,
    /// Blocks left (tier 3).
    pub remaining: Option<u64>,
    /// Root block (tier 3).
    pub root: Option<[i64; 3]>,
}

fn dist_sq(a: [i64; 3], b: [i64; 3]) -> i64 {
    (0..3).map(|i| (a[i] - b[i]) * (a[i] - b[i])).sum()
}

/// Scans from `origin`: every deposit within the tier's radius (straight-line
/// distance, edge included), nearest first, ties by id.
pub fn scan(tier: Prospector, origin: [i64; 3], deposits: &[Deposit]) -> Vec<MapMark> {
    let r2 = tier.radius() * tier.radius();
    let mut hits: Vec<(i64, &Deposit)> = deposits
        .iter()
        .map(|d| (dist_sq(origin, d.pos), d))
        .filter(|(d2, _)| *d2 <= r2)
        .collect();
    hits.sort_by_key(|(d2, d)| (*d2, d.id));
    hits.into_iter()
        .map(|(_, d)| MapMark {
            id: d.id,
            pos: d.pos,
            main_ore: d.main_ore.clone(),
            composition: (tier >= Prospector::T2).then(|| d.composition.clone()),
            remaining: (tier >= Prospector::T3).then_some(d.remaining),
            root: (tier >= Prospector::T3).then_some(d.root),
        })
        .collect()
}

/// The in-game map's prospecting layer. A mark never loses detail: a later scan
/// fills in what it shows and keeps what an earlier, finer scan wrote.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProspectMap {
    marks: BTreeMap<u32, MapMark>,
}

impl ProspectMap {
    /// Writes scan results into the map.
    pub fn record(&mut self, marks: Vec<MapMark>) {
        for mark in marks {
            match self.marks.get_mut(&mark.id) {
                None => {
                    self.marks.insert(mark.id, mark);
                }
                Some(old) => {
                    old.composition = mark.composition.or(old.composition.take());
                    old.remaining = mark.remaining.or(old.remaining);
                    old.root = mark.root.or(old.root);
                    old.pos = mark.pos;
                }
            }
        }
    }

    /// The mark of one deposit.
    pub fn get(&self, id: u32) -> Option<&MapMark> {
        self.marks.get(&id)
    }

    /// Number of marked deposits.
    pub fn len(&self) -> usize {
        self.marks.len()
    }

    /// Whether nothing is marked.
    pub fn is_empty(&self) -> bool {
        self.marks.is_empty()
    }
}
