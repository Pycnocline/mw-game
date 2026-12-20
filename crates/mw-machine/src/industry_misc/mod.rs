//! Scattered rules of the industry core (group `industry-misc`): controllers and
//! their tiers, the assembly line, culture tank, source chamber, beam cavity,
//! server room and research bench, and the compartment tank.
//!
//! Integer only and driven by game time or by counted steps, so the same inputs
//! give the same state at any update rate. Numbers the design does not give
//! (rates of higher tiers, recipes, yields) are parameters here and gaps in the
//! shard README, never invented.

pub mod beam;
pub mod compute;
pub mod controllers;
pub mod culture;
pub mod line;
pub mod order;
pub mod source;
pub mod tank;
