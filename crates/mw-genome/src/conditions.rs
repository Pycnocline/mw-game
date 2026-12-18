use serde::Deserialize;

use crate::Climate;

pub trait SiteView {
    fn climate(&self) -> Climate;
    fn block_within(&self, block: &str, radius: u8) -> bool;
    fn fluid_micro(&self, fluid: &str) -> u32;
    fn region(&self) -> &str;
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cond {
    HumidAtLeast(u8),
    HumidAtMost(u8),
    TempAtLeast(u8),
    TempAtMost(u8),
    NearBlock { block: String, radius: u8 },
    Fluid { name: String, micro: u32 },
    Region(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Missing {
    Humid { need: u8, have: u8 },
    Temp { need: u8, have: u8 },
    Block(String),
    Fluid { name: String, need: u32, have: u32 },
    Region(String),
}

impl Cond {
    pub(crate) fn valid(&self) -> bool {
        match self {
            Self::HumidAtLeast(n) | Self::HumidAtMost(n) => *n <= 2,
            Self::TempAtLeast(n) | Self::TempAtMost(n) => *n <= 4,
            Self::NearBlock { block, radius } => !block.is_empty() && *radius > 0,
            Self::Fluid { name, micro } => !name.is_empty() && *micro > 0,
            Self::Region(id) => !id.is_empty(),
        }
    }

    pub fn missing(&self, site: &dyn SiteView) -> Option<Missing> {
        match self {
            &Self::HumidAtLeast(need) | &Self::HumidAtMost(need) => {
                let have = site.climate().humid;
                let low = matches!(self, Self::HumidAtLeast(_));
                ((low && have < need) || (!low && have > need))
                    .then_some(Missing::Humid { need, have })
            }
            &Self::TempAtLeast(need) | &Self::TempAtMost(need) => {
                let have = site.climate().temp;
                let low = matches!(self, Self::TempAtLeast(_));
                ((low && have < need) || (!low && have > need))
                    .then_some(Missing::Temp { need, have })
            }
            Self::NearBlock { block, radius } => {
                (!site.block_within(block, *radius)).then(|| Missing::Block(block.clone()))
            }
            Self::Fluid { name, micro } => {
                let have = site.fluid_micro(name);
                (have < *micro).then(|| Missing::Fluid {
                    name: name.clone(),
                    need: *micro,
                    have,
                })
            }
            Self::Region(id) => (site.region() != id).then(|| Missing::Region(id.clone())),
        }
    }
}
