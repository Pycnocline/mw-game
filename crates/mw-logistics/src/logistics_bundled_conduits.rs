//! Bundled conduit rules: one cell holds up to four lanes (item, fluid,
//! energy, signal), each with per-face modes and a channel number, plus the
//! numbers of the item, fluid, energy and signal lanes and the speed kit.
//!
//! Times are milliseconds of game time, volumes millilitres, all integers.

use crate::belt::{Segment, PACKET};
use crate::conduit::{block_name, Family, MAX_TIER};
use crate::fluid::FluidSegment;
use crate::tier::Heat;
use crate::{Blocked, FluidId};
use mw_power::{rated_power, Power};
use std::collections::BTreeMap;

/// Time one packet needs in one item lane segment.
pub const ITEM_SEGMENT_MS: u32 = 250;
/// Interval between extractions of an extracting face.
pub const EXTRACT_INTERVAL_MS: u32 = 500;
/// Speed kits one conduit takes; each halves the interval.
pub const MAX_SPEED_KITS: u8 = 2;
/// Volume of one fluid lane segment.
pub const FLUID_SEGMENT_ML: u32 = 1_000;
/// Highest signal strength.
pub const MAX_SIGNAL: u8 = 15;
/// Channel number a new lane starts on.
pub const DEFAULT_CHANNEL: u8 = 1;

/// The four lanes a bundled cell can hold, one of each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Lane {
    /// Item packets.
    Item,
    /// One fluid per channel.
    Fluid,
    /// Energy at the tier of the energy conduit.
    Energy,
    /// A 0 to 15 strength.
    Signal,
}

/// What one face of a lane does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaceMode {
    /// Takes cargo in from outside (the default).
    Feed,
    /// Pulls cargo from the neighbour on this face.
    Extract,
}

/// Why a bundle change was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BundleError {
    /// The cell already has this lane.
    LaneTaken,
    /// The cell has no such lane.
    NoLane,
    /// Face index is not 0 to 5.
    BadFace,
    /// Already at [`MAX_SPEED_KITS`].
    TooManyKits,
    /// Strength is above [`MAX_SIGNAL`].
    SignalTooStrong,
}

/// One lane of a bundled cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LaneState {
    /// Mode of each of the six faces.
    pub faces: [FaceMode; 6],
    /// Channel number; lanes only join with the same number.
    pub channel: u8,
}

impl Default for LaneState {
    fn default() -> Self {
        Self {
            faces: [FaceMode::Feed; 6],
            channel: DEFAULT_CHANNEL,
        }
    }
}

/// A bundled conduit cell.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bundle {
    lanes: BTreeMap<Lane, LaneState>,
    speed_kits: u8,
    /// Cover plate fitted. Looks only; it never changes connections.
    pub cover: bool,
}

impl Bundle {
    /// An empty cell.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a lane with all faces feeding and channel 1.
    pub fn add_lane(&mut self, lane: Lane) -> Result<(), BundleError> {
        if self.lanes.contains_key(&lane) {
            return Err(BundleError::LaneTaken);
        }
        self.lanes.insert(lane, LaneState::default());
        Ok(())
    }

    /// The lane's state, if the cell has it.
    pub fn lane(&self, lane: Lane) -> Option<&LaneState> {
        self.lanes.get(&lane)
    }

    /// Number of lanes held (at most 4).
    pub fn lane_count(&self) -> usize {
        self.lanes.len()
    }

    /// Sets one face of a lane.
    pub fn set_face(&mut self, lane: Lane, face: usize, mode: FaceMode) -> Result<(), BundleError> {
        let st = self.lanes.get_mut(&lane).ok_or(BundleError::NoLane)?;
        *st.faces.get_mut(face).ok_or(BundleError::BadFace)? = mode;
        Ok(())
    }

    /// Sets the channel number of a lane.
    pub fn set_channel(&mut self, lane: Lane, channel: u8) -> Result<(), BundleError> {
        self.lanes
            .get_mut(&lane)
            .ok_or(BundleError::NoLane)?
            .channel = channel;
        Ok(())
    }

    /// Fits a speed kit.
    pub fn add_speed_kit(&mut self) -> Result<(), BundleError> {
        if self.speed_kits >= MAX_SPEED_KITS {
            return Err(BundleError::TooManyKits);
        }
        self.speed_kits += 1;
        Ok(())
    }

    /// Interval between extractions: 500 ms, halved by each kit (250, 125).
    pub fn extract_interval_ms(&self) -> u32 {
        EXTRACT_INTERVAL_MS >> self.speed_kits
    }

    /// Whether the two cells join on `lane`: both have it, same channel.
    /// The cover plate plays no part.
    pub fn joins(&self, other: &Bundle, lane: Lane) -> bool {
        match (self.lane(lane), other.lane(lane)) {
            (Some(a), Some(b)) => a.channel == b.channel,
            _ => false,
        }
    }
}

/// An item lane segment: 250 ms per packet, packets of up to 4 items.
pub fn item_segment() -> Segment {
    Segment {
        service_ms: ITEM_SEGMENT_MS,
        packet: PACKET,
    }
}

/// A fluid lane segment: 1,000 ml, throughput as the existing tier 0 fluid pipe.
pub fn fluid_segment() -> FluidSegment {
    FluidSegment {
        capacity_ml: FLUID_SEGMENT_ML,
        ..FluidSegment::tier(0)
    }
}

/// The hottest fluid a fluid lane takes: medium heat.
pub const FLUID_HEAT_RATING: Heat = Heat::Warm;

/// Fluid kinds on the channels of fluid lanes: one kind per channel at a time.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FluidChannels {
    held: BTreeMap<u8, FluidId>,
}

impl FluidChannels {
    /// Lets `fluid` use `channel`. Refused when another kind is in it.
    pub fn claim(&mut self, channel: u8, fluid: FluidId) -> Result<(), Blocked> {
        match self.held.get(&channel) {
            Some(&f) if f != fluid => Err(Blocked::FluidMismatch),
            _ => {
                self.held.insert(channel, fluid);
                Ok(())
            }
        }
    }

    /// Frees the channel once its lane is empty.
    pub fn release(&mut self, channel: u8) {
        self.held.remove(&channel);
    }
}

/// Energy conduit of tier `tier`: same tier as the cable of that tier.
/// Returns its block name and the power it carries per second.
pub fn energy_conduit(tier: u8) -> Option<(String, Power)> {
    (tier <= MAX_TIER).then(|| (format!("base:conduit_energy_t{tier}"), rated_power(tier)))
}

/// The cable block an energy conduit of `tier` matches.
pub fn matching_cable(tier: u8) -> String {
    block_name(Family::Cable, tier)
}

/// A signal lane value: strength 0 to 15, passed on unchanged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Signal(u8);

impl Signal {
    /// Sets the strength, refusing values above 15.
    pub fn new(strength: u8) -> Result<Self, BundleError> {
        if strength > MAX_SIGNAL {
            return Err(BundleError::SignalTooStrong);
        }
        Ok(Self(strength))
    }

    /// The strength carried to the other end. No arithmetic is applied.
    pub fn strength(self) -> u8 {
        self.0
    }
}
