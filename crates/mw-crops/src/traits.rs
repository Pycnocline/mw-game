use mw_genome::{purpose, Roller};

pub const TRAIT_MAX: u8 = 15;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Traits {
    pub growth: u8,
    pub fruit: u8,
    pub resist: u8,
}
pub const WILD_TRAITS: Traits = Traits {
    growth: 2,
    fruit: 2,
    resist: 2,
};

impl Traits {
    pub(crate) fn valid(self) -> bool {
        self.growth.max(self.fruit).max(self.resist) <= TRAIT_MAX
    }
}

pub fn stage_ms(base_ms: u32, growth: u8, pacing_percent: u32) -> u32 {
    let base = (u64::from(base_ms) * 100).div_ceil(100 + 5 * u64::from(growth));
    let paced = (base * u64::from(pacing_percent)).div_ceil(100);
    paced.min(u64::from(u32::MAX)) as u32
}
pub fn yield_percent(fruit: u8) -> u32 {
    100 + 8 * u32::from(fruit)
}
pub fn tol_bonus(resist: u8) -> u8 {
    (resist / 5).min(3)
}
pub fn nutrient_per_stage(growth: u8) -> u32 {
    1 + u32::from(growth) / 5
}
pub fn drift(roll: u16) -> i8 {
    match roll {
        0..=1499 => -1,
        1500..=6999 => 0,
        7000..=8999 => 1,
        _ => 2,
    }
}

pub fn inherit_traits(a: Traits, b: Traits, r: &mut dyn Roller) -> Traits {
    let mut pick = |x: u8, y: u8, code: u32| {
        let avg = ((u64::from(x) + u64::from(y)) / 2) as u8;
        avg.saturating_add_signed(drift(r.next(purpose::CROPS | code)))
            .min(TRAIT_MAX)
    };
    Traits {
        growth: pick(a.growth, b.growth, 5),
        fruit: pick(a.fruit, b.fruit, 6),
        resist: pick(a.resist, b.resist, 7),
    }
}
