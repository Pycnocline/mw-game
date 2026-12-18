use mw_genome::{Capacity, Climate, Gene, Genome, SiteView, Space};
use mw_husbandry::{BeeRules, HiveIo, PodIo, Queen};

pub fn rules() -> BeeRules {
    BeeRules::from_json(include_str!("../fixtures/bees.json")).unwrap()
}

pub fn queen(species: u16, work: u16) -> Queen {
    let g = Genome {
        genes: [species, work, 1, 1, 1, 1].map(Gene::pure).to_vec(),
        identified: 0,
    };
    Queen {
        genome: g.clone(),
        mate: g,
    }
}

pub struct Io {
    pub power: u32,
    pub climate: Climate,
    pub cap: Capacity,
    pub medium: u32,
}
impl Default for Io {
    fn default() -> Self {
        Self {
            power: 128,
            climate: Climate { temp: 2, humid: 1 },
            cap: Capacity(1000),
            medium: 600,
        }
    }
}
impl SiteView for Io {
    fn climate(&self) -> Climate {
        self.climate
    }
    fn block_within(&self, _: &str, _: u8) -> bool {
        false
    }
    fn fluid_micro(&self, _: &str) -> u32 {
        0
    }
    fn region(&self) -> &str {
        "plain"
    }
}
impl HiveIo for Io {
    fn power_w(&self) -> u32 {
        self.power
    }
    fn space(&self) -> &dyn Space {
        &self.cap
    }
    fn site(&self) -> &dyn SiteView {
        self
    }
}
impl PodIo for Io {
    fn power_w(&self) -> u32 {
        self.power
    }
    fn space(&self) -> &dyn Space {
        &self.cap
    }
    fn take_medium(&mut self, _: &str, micro: u32) -> bool {
        if self.medium < micro {
            return false;
        }
        self.medium -= micro;
        true
    }
}
