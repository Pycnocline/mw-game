//! Later machine cover rules: inline filter, regulator, splitter and recipe
//! filter that sit directly between two devices, the fluid meter cover, the
//! readout cover, the switch cover and the tag and wear filter cards.
//!
//! Integer arithmetic only; the meter runs on fixed game-time ticks. Cargo
//! a receiver refuses always goes back to the source, nothing is destroyed.

mod cards;
mod inline;
mod meter;

pub use cards::*;
pub use inline::*;
pub use meter::*;
