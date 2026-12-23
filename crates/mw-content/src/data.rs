//! Shape of `data/tier1.json`. Names only: blocks and items are resolved on load.

use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub struct Tier1 {
    /// Fluid keys. A fluid's id is its position here plus one.
    #[serde(default)]
    pub fluids: Vec<String>,
    #[serde(default)]
    pub fluid_recipes: Vec<FluidRecipeDef>,
    #[serde(default)]
    pub cables: Vec<CableDef>,
    #[serde(default)]
    pub generators: Vec<GeneratorDef>,
    /// Blocks that count as flowing liquid for terrain-driven generators.
    #[serde(default)]
    pub liquids: Vec<String>,
    #[serde(default)]
    pub fluid_generators: Vec<FluidGeneratorDef>,
    #[serde(default)]
    pub transformers: Vec<TransformerDef>,
    /// One-way valve blocks.
    #[serde(default)]
    pub diodes: Vec<String>,
    /// Blocks that carry rotation from a water wheel or wind hub.
    #[serde(default)]
    pub shafts: Vec<String>,
    #[serde(default)]
    pub gearboxes: Vec<String>,
    #[serde(default)]
    pub bus: Vec<BusDef>,
    #[serde(default)]
    pub storages: Vec<StorageDef>,
    #[serde(default)]
    pub machines: Vec<MachineDef>,
}

#[derive(Deserialize)]
pub struct CableDef {
    pub block: String,
    pub tier: u8,
    /// Units per second.
    pub capacity: u64,
    /// A line switch: a cable that can be opened and closed by hand.
    #[serde(default)]
    pub switch: bool,
    /// An in-line grid meter: a cable whose window shows the power passing through.
    #[serde(default)]
    pub meter: bool,
}

/// A generator that burns fluid from its own input tank, fed by pipes.
#[derive(Deserialize)]
pub struct FluidGeneratorDef {
    pub block: String,
    pub tier: u8,
    pub width: u8,
    pub max_output: u64,
    pub priority: u8,
    /// Tank size in millilitres.
    pub tank_ml: u32,
    /// Fluid key to milliunits of energy per millilitre.
    pub fuels: BTreeMap<String, u64>,
    /// Second input tank: drawn alongside the fuel (fuel cells).
    #[serde(default)]
    pub oxidizer: Option<ReagentDef>,
    /// First output tank: filled as the fuel burns (fuel cells make water).
    #[serde(default)]
    pub product: Option<ReagentDef>,
    /// Size of the output tank in millilitres; needed with `product`.
    #[serde(default)]
    pub out_ml: u32,
}

/// A fluid taken or made per millilitre of fuel, in thousandths of a millilitre.
#[derive(Deserialize)]
pub struct ReagentDef {
    pub fluid: String,
    pub permille: u64,
}

/// A block that joins cables of `high_tier` and the tier below.
#[derive(Deserialize)]
pub struct TransformerDef {
    pub block: String,
    pub high_tier: u8,
}

/// A busbar line (`line`), relay tower (`relay`), terminal (`terminal`) or
/// remote station (`remote`). Lines and relays carry `capacity` units per
/// second; a terminal joins a segment of `tier`.
#[derive(Deserialize)]
pub struct BusDef {
    pub block: String,
    pub kind: String,
    #[serde(default)]
    pub capacity: u64,
    #[serde(default)]
    pub tier: u8,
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
    /// `"sun"` for a panel whose output follows the day, `"flow:N/D"` for a wheel
    /// that gives N/D units per liquid cell around it.
    #[serde(default)]
    pub free: Option<String>,
    /// Units one hand turn adds to the buffer; set for hand-turned generators.
    #[serde(default)]
    pub turn_units: Option<u64>,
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
    /// Further stations whose item recipes also run here (a parallel-structure
    /// controller covers several processes with one set of ports).
    #[serde(default)]
    pub also: Vec<String>,
    pub tier: u8,
    pub slots: usize,
    pub width: u8,
    pub input_cap: u32,
    pub output_cap: u32,
    #[serde(default)]
    pub tanks_in: Vec<u32>,
    #[serde(default)]
    pub tanks_out: Vec<u32>,
    /// 冷启动要多烧的毫秒数（小锅炉升温），没写就没有升温。
    #[serde(default)]
    pub warmup_ms: u64,
    /// 一批并几份配方（`Machine::set_bulk`），没写就是一份。
    #[serde(default)]
    pub bulk: u32,
    /// 运行所需的世界条件（`water_surface` 或 `daylight`），没写则不限。
    #[serde(default)]
    pub world_input: Option<String>,
    /// 是否为手动/信号控制的阀门（默认关闭；暂定待平衡）。
    #[serde(default)]
    pub controlled: bool,
}

/// A recipe on fluids. Millilitres in and out; the machine's station key picks the
/// machine. Energy is for the whole batch, in units, and must be whole power.
#[derive(Deserialize)]
pub struct FluidRecipeDef {
    pub key: String,
    pub station: String,
    pub inputs: Vec<(String, u32)>,
    pub outputs: Vec<(String, u32)>,
    /// Items the batch also takes (a boiler's fuel), by item key.
    #[serde(default)]
    pub items: Vec<(String, u32)>,
    pub time_ms: u32,
    pub energy: u32,
    /// Items the batch also makes (a caster's ingots, plates and gears), by item key.
    #[serde(default)]
    pub item_outputs: Vec<(String, u32)>,
    /// Outputs come out of the ground; the world's source gate limits them.
    #[serde(default)]
    pub source: bool,
}
