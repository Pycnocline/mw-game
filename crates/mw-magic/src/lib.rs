//! Essence line: the optional second progression route (成分、环境场、结构布局).
//!
//! Everything here is integer and independent of how time is cut. The crate knows
//! no world, no items registry and no save format: items are plain string keys,
//! and the only link to the rest of the game is [`mw_power::PowerClient`].
//!
//! * [`Essence`] and [`Spectrum`]: the ten essences and an item's contents.
//! * [`derive_spectra`]: spectra of crafted items, derived from recipes.
//! * [`Furnace`], [`cauldron`]: breaking items into essence, with output protection.
//! * [`Zone`], [`Tower`]: regenerating area fields and the towers that draw them.
//! * [`stability`], [`Infusion`]: pedestal layout and infusing a high tier item.
//! * [`Burner`], [`check_no_arbitrage`]: essence power with the loop-profit guard.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

pub mod magic_essence_research_1;
pub mod magic_essence_research_2;
pub mod magic_essence_research_later;
pub mod magic_flower_mana_network;
pub mod magic_infusion_interface;

mod bridge;
mod cauldron;
mod derive;
mod essence;
mod field;
mod furnace;
mod infusion;
pub mod magic_automation_arms;
pub mod magic_essence_network_storage;
pub mod magic_essence_network_storage_later;
pub mod magic_flower_mana_network_later;
pub mod magic_misc;
pub mod magic_misc_later;

pub use bridge::{check_no_arbitrage, Arbitrage, Burner, BURNER_MAX_PER_S, ENERGY_PER_HEAT};
pub use cauldron::{cauldron, CauldronError, CAULDRON_MS};
pub use derive::{derive_spectra, DeriveError, DeriveRecipe};
pub use essence::{Essence, Spectrum, ESSENCE_COUNT};
pub use field::{Tower, Zone};
pub use furnace::{dissolve_ms, Furnace, Waiting, FURNACE_POWER, TANK_CAP};
pub use infusion::{stability, Infusion, Stability, BASE_STABILITY, MAX_SIDE};
