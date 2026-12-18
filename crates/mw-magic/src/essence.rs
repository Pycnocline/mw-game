use std::ops::{Index, IndexMut};

pub const ESSENCE_COUNT: usize = 10;

/// The four base essences and the six compounds made from two of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Essence {
    /// 刚: structure.
    Rigid,
    /// 流: motion.
    Flow,
    /// 炽: heat and energy.
    Heat,
    /// 蚀: decay.
    Decay,
    /// 韧 = 刚 + 流.
    Tough,
    /// 铸 = 刚 + 炽.
    Cast,
    /// 锈 = 刚 + 蚀.
    Rust,
    /// 汽 = 流 + 炽.
    Steam,
    /// 淤 = 流 + 蚀.
    Silt,
    /// 烬 = 炽 + 蚀.
    Ash,
}

impl Essence {
    pub const ALL: [Essence; ESSENCE_COUNT] = [
        Essence::Rigid,
        Essence::Flow,
        Essence::Heat,
        Essence::Decay,
        Essence::Tough,
        Essence::Cast,
        Essence::Rust,
        Essence::Steam,
        Essence::Silt,
        Essence::Ash,
    ];

    /// Stable key for data files.
    pub fn key(self) -> &'static str {
        match self {
            Essence::Rigid => "rigid",
            Essence::Flow => "flow",
            Essence::Heat => "heat",
            Essence::Decay => "decay",
            Essence::Tough => "tough",
            Essence::Cast => "cast",
            Essence::Rust => "rust",
            Essence::Steam => "steam",
            Essence::Silt => "silt",
            Essence::Ash => "ash",
        }
    }

    pub fn from_key(key: &str) -> Option<Essence> {
        Self::ALL.into_iter().find(|e| e.key() == key)
    }

    /// Display name shown to players.
    pub fn name(self) -> &'static str {
        ["刚", "流", "炽", "蚀", "韧", "铸", "锈", "汽", "淤", "烬"][self as usize]
    }

    pub fn is_base(self) -> bool {
        (self as usize) < 4
    }

    /// The two base essences a compound is made of, one each for 2 compound units.
    pub fn parts(self) -> Option<(Essence, Essence)> {
        use Essence::*;
        match self {
            Tough => Some((Rigid, Flow)),
            Cast => Some((Rigid, Heat)),
            Rust => Some((Rigid, Decay)),
            Steam => Some((Flow, Heat)),
            Silt => Some((Flow, Decay)),
            Ash => Some((Heat, Decay)),
            _ => None,
        }
    }
}

/// Amounts of every essence, in whole units.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Spectrum(pub [u32; ESSENCE_COUNT]);

impl Spectrum {
    pub fn new(parts: &[(Essence, u32)]) -> Spectrum {
        let mut s = Spectrum::default();
        for &(e, n) in parts {
            s[e] += n;
        }
        s
    }

    pub fn total(&self) -> u32 {
        self.0.iter().sum()
    }

    /// Number of essences with a nonzero amount.
    pub fn kinds(&self) -> usize {
        self.0.iter().filter(|&&n| n > 0).count()
    }

    pub fn is_empty(&self) -> bool {
        self.total() == 0
    }

    pub fn add(&mut self, other: &Spectrum, times: u32) {
        for (a, b) in self.0.iter_mut().zip(other.0) {
            *a += b * times;
        }
    }

    /// Divide every amount, rounding down.
    pub fn div(&mut self, by: u32) {
        for a in &mut self.0 {
            *a /= by.max(1);
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (Essence, u32)> + '_ {
        Essence::ALL
            .into_iter()
            .map(|e| (e, self[e]))
            .filter(|&(_, n)| n > 0)
    }
}

impl Index<Essence> for Spectrum {
    type Output = u32;
    fn index(&self, e: Essence) -> &u32 {
        &self.0[e as usize]
    }
}

impl IndexMut<Essence> for Spectrum {
    fn index_mut(&mut self, e: Essence) -> &mut u32 {
        &mut self.0[e as usize]
    }
}
