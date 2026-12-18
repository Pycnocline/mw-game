pub const ROLL_RANGE: u16 = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RollKey {
    pub seed: u64,
    pub subject: u64,
    pub event: u64,
    pub purpose: u32,
}

fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

pub fn roll(key: RollKey) -> u16 {
    let object = mix(mix(key.seed) ^ key.subject);
    let value = mix(mix(object ^ key.event) ^ u64::from(key.purpose));
    (value % u64::from(ROLL_RANGE)) as u16
}

pub trait Roller {
    fn next(&mut self, purpose: u32) -> u16;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyedRoller {
    pub seed: u64,
    pub subject: u64,
    pub event: u64,
}

impl Roller for KeyedRoller {
    fn next(&mut self, purpose: u32) -> u16 {
        roll(RollKey {
            seed: self.seed,
            subject: self.subject,
            event: self.event,
            purpose,
        })
    }
}

/// A strict test source. Asking for an unexpected roll fails the test.
pub struct SeqRoller {
    values: std::vec::IntoIter<u16>,
}

impl SeqRoller {
    pub fn new(seq: &[u16]) -> Self {
        Self {
            values: Vec::from(seq).into_iter(),
        }
    }

    pub fn left(&self) -> usize {
        self.values.len()
    }
}

impl Roller for SeqRoller {
    fn next(&mut self, _purpose: u32) -> u16 {
        self.values.next().expect("test roll sequence exhausted")
    }
}

pub mod purpose {
    pub const fn inherit(locus: u8, side: u8) -> u32 {
        0x0100_0000 | ((locus as u32) << 8) | side as u32
    }
    pub const fn mutate(row: u16) -> u32 {
        0x0200_0000 | row as u32
    }

    pub const CROPS: u32 = 0x1000_0000;
    pub const HUSB: u32 = 0x2000_0000;
    pub const CULTURE: u32 = 0x3000_0000;
}
