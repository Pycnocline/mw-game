//! Wide item pipes, wide fluid pipes and quad fluid pipes.

use crate::belt::Segment;
use crate::fluid::{FluidLine, FluidSegment};
use crate::tier::{Class, Material, PipeRules, Size, TierRules};

/// A wide pipe costs three times the material of a standard one.
pub const WIDE_MATERIAL_FACTOR: u32 = 3;
/// A quad pipe carries four isolated channels.
pub const QUAD_CHANNELS: usize = 4;

fn metal(tier: u8) -> Material {
    Material {
        class: Class::Metal,
        tier: u32::from(tier.min(7)),
    }
}

/// Material needed for a wide pipe whose standard version takes `base`.
pub fn wide_material_cost(base: u32) -> u32 {
    base * WIDE_MATERIAL_FACTOR
}

/// Segment of a wide item pipe at process tier `tier` (0 to 7): the same
/// service time as the standard pipe, a packet of up to 8 items.
pub fn wide_item_segment(tier: u8) -> Segment {
    TierRules.item_segment(metal(tier), Size::Wide)
}

/// Whether breaking a pipe scatters its cargo. Plain wide pipes scatter,
/// sealed ones keep the cargo and its progress.
pub fn scatters_on_break(sealed: bool) -> bool {
    !sealed
}

/// Segment of a wide fluid pipe: four times the volume and throughput of the
/// standard pipe of the same tier.
pub fn wide_fluid_segment(tier: u8) -> FluidSegment {
    TierRules
        .fluid_segment(metal(tier), Size::Wide)
        .unwrap_or(FluidSegment::tier(0))
}

/// One channel of a quad pipe: half of the standard pipe of the same tier.
pub fn quad_channel_segment(tier: u8) -> FluidSegment {
    let s = FluidSegment::tier(u32::from(tier.min(7)));
    FluidSegment {
        capacity_ml: s.capacity_ml / 2,
        rate_ml_per_s: s.rate_ml_per_s / 2,
    }
}

/// A quad pipe run: four lines that never mix, each its own fluid.
#[derive(Clone, Debug)]
pub struct QuadLine {
    channels: Vec<FluidLine>,
}

impl QuadLine {
    /// A run of `len` segments at `tier`.
    pub fn new(tier: u8, len: usize) -> Self {
        let seg = quad_channel_segment(tier);
        Self {
            channels: (0..QUAD_CHANNELS)
                .map(|_| FluidLine::new(vec![seg; len]))
                .collect(),
        }
    }

    /// Channel `i` (0 to 3) to advance with its own tanks.
    pub fn channel(&mut self, i: usize) -> Option<&mut FluidLine> {
        self.channels.get_mut(i)
    }
}
