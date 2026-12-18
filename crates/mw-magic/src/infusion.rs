use crate::essence::Spectrum;

pub const BASE_STABILITY: i32 = 40;
/// Side pedestals around the centre.
pub const MAX_SIDE: usize = 8;
const PAIR_BONUS: i32 = 10;
const LONE_PENALTY: i32 = 15;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stability {
    pub value: i32,
    pub required: i32,
    /// 1-based numbers of filled pedestals without a matching opposite one.
    pub unpaired: Vec<usize>,
}

impl Stability {
    pub fn ok(&self) -> bool {
        self.value >= self.required
    }

    /// How many points short, zero when it can start.
    pub fn deficit(&self) -> i32 {
        (self.required - self.value).max(0)
    }
}

/// Stability of a layout: 40 base, +10 per pair, −15 per unpaired pedestal. A pair
/// is the two opposite pedestals (numbers n and n + 4) holding the same item. No
/// dice. `side[i]` is the item key on pedestal i + 1, if any.
pub fn stability(side: &[Option<&str>; MAX_SIDE], required: i32) -> Stability {
    let mut value = BASE_STABILITY;
    let mut unpaired = Vec::new();
    for i in 0..MAX_SIDE / 2 {
        match (side[i], side[i + MAX_SIDE / 2]) {
            (Some(a), Some(b)) if a == b => value += PAIR_BONUS,
            (a, b) => {
                for (idx, it) in [(i, a), (i + MAX_SIDE / 2, b)] {
                    if it.is_some() {
                        value -= LONE_PENALTY;
                        unpaired.push(idx + 1);
                    }
                }
            }
        }
    }
    unpaired.sort_unstable();
    Stability {
        value,
        required,
        unpaired,
    }
}

/// An infusion in progress: pulls the listed essences in order. Waiting for a
/// missing one keeps what was already taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Infusion {
    need: Spectrum,
    taken: Spectrum,
}

impl Infusion {
    pub fn new(need: Spectrum) -> Infusion {
        Infusion {
            need,
            taken: Spectrum::default(),
        }
    }

    /// Take what the supply has, in essence order, up to the need. Returns true when done.
    pub fn pull(&mut self, supply: &mut Spectrum) -> bool {
        for i in 0..self.need.0.len() {
            let n = (self.need.0[i] - self.taken.0[i]).min(supply.0[i]);
            self.taken.0[i] += n;
            supply.0[i] -= n;
        }
        self.done()
    }

    pub fn done(&self) -> bool {
        self.taken == self.need
    }

    /// What is still missing.
    pub fn missing(&self) -> Spectrum {
        let mut m = self.need;
        for (a, b) in m.0.iter_mut().zip(self.taken.0) {
            *a -= b;
        }
        m
    }
}
