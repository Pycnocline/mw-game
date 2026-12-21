//! Scattered later-phase rules of the industry core (group
//! `industry-misc-later`): signal parts, the foundry and component-line
//! structures, reinforced glass, boards and surface-mount parts, the hand
//! grindstone, the scrubber and depleted rods, and the multi-fluid port.
//!
//! Integer only and driven by game time or by counted steps. Numbers the design
//! does not give (rates, timer periods, recipes, throughput of tiers) are
//! parameters here and gaps in the shard README, never invented.

pub mod board;
pub mod fluid;
pub mod grind;
pub mod lines;
pub mod signal;
