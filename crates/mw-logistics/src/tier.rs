//! Pipe speed and heat limits derived from material class and process tier.
//!
//! The formulas live behind [`PipeRules`] so they can be replaced without
//! touching lines. [`TierRules`] is the default from the material design.

use crate::belt::{Segment, PACKET};
use crate::fluid::FluidSegment;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Metal,
    Crystal,
    Mineral,
    Polymer,
}

/// What a pipe is made of. `tier` is the material's process tier, 0 to 7.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Material {
    pub class: Class,
    pub tier: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Heat {
    Ambient,
    Warm,
    Hot,
    Extreme,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Standard,
    Wide,
}

pub trait PipeRules {
    fn item_segment(&self, m: Material, size: Size) -> Segment;
    /// `None` when the material cannot make a fluid pipe.
    fn fluid_segment(&self, m: Material, size: Size) -> Option<FluidSegment>;
    fn heat_rating(&self, m: Material) -> Heat;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TierRules;

impl PipeRules for TierRules {
    fn item_segment(&self, m: Material, size: Size) -> Segment {
        let service_ms = match m.tier {
            0..=1 => 1_000,
            2..=3 => 500,
            _ => 250,
        };
        let packet = if size == Size::Wide {
            PACKET * 2
        } else {
            PACKET
        };
        Segment { service_ms, packet }
    }

    fn fluid_segment(&self, m: Material, size: Size) -> Option<FluidSegment> {
        if matches!(m.class, Class::Crystal | Class::Mineral) {
            return None;
        }
        let base = FluidSegment::tier(m.tier.min(7));
        let k = if size == Size::Wide { 4 } else { 1 };
        Some(FluidSegment {
            capacity_ml: base.capacity_ml * k,
            rate_ml_per_s: base.rate_ml_per_s * k,
        })
    }

    fn heat_rating(&self, m: Material) -> Heat {
        match m.class {
            Class::Metal => match (m.tier / 2).min(3) {
                0 => Heat::Ambient,
                1 => Heat::Warm,
                2 => Heat::Hot,
                _ => Heat::Extreme,
            },
            _ => Heat::Ambient,
        }
    }
}
