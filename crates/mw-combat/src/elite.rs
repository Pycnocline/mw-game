pub const ELITE_PER_MYRIAD: u32 = 200;
pub const ELITE_MIN_DISTANCE: u32 = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Affix {
    Sturdy,
    Swift,
    Heavy,
    Regen,
    Guard,
    Fireproof,
}
impl Affix {
    /// 内容表里的标识，如 `base:affix_sturdy`。
    pub fn id(self) -> &'static str {
        match self {
            Affix::Sturdy => "base:affix_sturdy",
            Affix::Swift => "base:affix_swift",
            Affix::Heavy => "base:affix_heavy",
            Affix::Regen => "base:affix_regen",
            Affix::Guard => "base:affix_guard",
            Affix::Fireproof => "base:affix_fireproof",
        }
    }

    /// 由标识反查词缀；不认识的标识返回 `None`。
    pub fn from_id(id: &str) -> Option<Self> {
        AFFIXES.into_iter().find(|a| a.id() == id)
    }
}
pub(crate) const AFFIXES: [Affix; 6] = [
    Affix::Sturdy,
    Affix::Swift,
    Affix::Heavy,
    Affix::Regen,
    Affix::Guard,
    Affix::Fireproof,
];

pub fn elite_roll(enabled: bool, dist_to_base: u32, judge: u32) -> bool {
    enabled && dist_to_base > ELITE_MIN_DISTANCE && judge < ELITE_PER_MYRIAD
}
pub fn pick_affixes(j_count: u32, j1: u32, j2: u32) -> Vec<Affix> {
    let first = (j1 % 6) as usize;
    let mut picks = vec![AFFIXES[first]];
    if j_count >= 5000 {
        picks.push(AFFIXES[(first + 1 + (j2 % 5) as usize) % 6]);
    }
    picks
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Elite {
    pub affixes: Vec<Affix>,
}
impl Elite {
    pub fn max_hp(&self, base: u32) -> u32 {
        if self.affixes.contains(&Affix::Sturdy) {
            base.saturating_mul(2)
        } else {
            base
        }
    }
    pub fn speed_percent(&self) -> u32 {
        if self.affixes.contains(&Affix::Swift) {
            130
        } else {
            100
        }
    }
    pub fn damage_percent(&self) -> u32 {
        if self.affixes.contains(&Affix::Heavy) {
            150
        } else {
            100
        }
    }
    pub fn regen_per_s(&self) -> u32 {
        u32::from(self.affixes.contains(&Affix::Regen))
    }
    pub fn escorts(&self) -> u32 {
        2 * u32::from(self.affixes.contains(&Affix::Guard))
    }
    pub fn fire_immune(&self) -> bool {
        self.affixes.contains(&Affix::Fireproof)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fighter {
    pub hp: u32,
    pub max_hp: u32,
    pub regen_per_s: u32,
}
impl Fighter {
    pub fn second(&mut self, dmg: u32) -> bool {
        self.hp = self.hp.saturating_sub(dmg);
        if self.hp == 0 {
            return true;
        }
        self.hp = self.hp.saturating_add(self.regen_per_s).min(self.max_hp);
        false
    }
}
