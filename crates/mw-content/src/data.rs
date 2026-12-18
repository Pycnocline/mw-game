//! Shape of `data/tier1.json`. Names only: blocks and items are resolved on load.

use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub struct Tier1 {
    pub cables: Vec<CableDef>,
    pub generators: Vec<GeneratorDef>,
    pub storages: Vec<StorageDef>,
    pub machines: Vec<MachineDef>,
}

#[derive(Deserialize)]
pub struct CableDef {
    pub block: String,
    pub tier: u8,
    /// Units per second.
    pub capacity: u64,
}

#[derive(Deserialize)]
pub struct FuelDef {
    pub tank_units: u64,
    /// Item key to units of energy per item.
    pub items: BTreeMap<String, u64>,
}

#[derive(Deserialize)]
pub struct GeneratorDef {
    pub block: String,
    pub tier: u8,
    pub width: u8,
    pub max_output: u64,
    pub priority: u8,
    pub fuel: Option<FuelDef>,
}

#[derive(Deserialize)]
pub struct StorageDef {
    pub block: String,
    pub tier: u8,
    pub width: u8,
    pub capacity_units: u64,
    pub leak: u64,
    /// `free_only` or `any`.
    pub charge: String,
    pub priority: u8,
}

#[derive(Deserialize)]
pub struct MachineDef {
    pub block: String,
    /// Recipes with this station key run in the machine.
    pub station: String,
    pub tier: u8,
    pub slots: usize,
    pub width: u8,
    pub input_cap: u32,
    pub output_cap: u32,
}
