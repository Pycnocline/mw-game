use crate::content_lines::LineParts;
use crate::content_recipes::machine_recipes;
use crate::data::*;
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_machine::{
    CableKind, Factory, FluidFuel, FluidIo, FuelSpec, GeneratorKind, MachineKind, Mode, Recipe,
    StorageKind,
};
use mw_power::ChargeMode;
use mw_world::{BlockId, BlockRegistry};
use std::collections::BTreeMap;

pub const TIER1_JSON: &str = include_str!("../data/tier1.json");
/// Fluid machines and recipes of the first chemistry step.
pub const CHEM1_JSON: &str = include_str!("../data/chem1.json");

/// Fluid recipe ids start here so they never meet item recipe ids of a station.
pub(crate) const FLUID_RECIPE_BASE: u32 = 100_000;
/// 机器壳化工配方的编号起点，与一档化工配方的编号段错开。
pub(crate) const SHELL_FLUID_RECIPE_BASE: u32 = 110_000;
/// 电力分片流体配方（锅炉）的编号起点。
pub(crate) const POWER_FLUID_RECIPE_BASE: u32 = 120_000;
/// 机器壳行为映射（`shell_machines.json`）自带的流体配方编号起点，如混合机的浆料。
pub(crate) const SHELL_MACHINE_FLUID_RECIPE_BASE: u32 = 130_000;

/// Energy per unit, in milliunits.
const MILLI: u64 = 1000;

#[derive(Debug, PartialEq, Eq)]
pub struct ContentError(pub String);

impl std::fmt::Display for ContentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

pub(crate) fn err<T>(msg: String) -> Result<T, ContentError> {
    Err(ContentError(msg))
}

/// Resolved first-tier content, ready to register on a [`Factory`].
pub struct Content {
    cables: Vec<(BlockId, CableKind)>,
    pub(crate) generators: Vec<(BlockId, GeneratorKind)>,
    pub(crate) transformers: Vec<(BlockId, u8)>,
    lines: LineParts,
    pub(crate) bus: Vec<(BlockId, mw_machine::BusBlock)>,
    pub(crate) liquids: Vec<BlockId>,
    pub(crate) manual: Vec<(BlockId, u64)>,
    pub(crate) fluid_generators: Vec<(BlockId, GeneratorKind, FluidFuel)>,
    storages: Vec<(BlockId, StorageKind)>,
    pub(crate) machines: Vec<(BlockId, MachineKind)>,
    pub(crate) warmups: Vec<(BlockId, u64)>,
    pub(crate) bulks: Vec<(BlockId, u32)>,
    pub(crate) world_inputs: Vec<(BlockId, mw_machine::WorldInput)>,
    pub(crate) controlled: Vec<BlockId>,
    pub(crate) recipes: BTreeMap<BlockId, Vec<Recipe>>,
    fluids: Vec<String>,
    pub(crate) skipped: Vec<String>,
    pub(crate) unmade: Vec<String>,
}

impl Content {
    pub fn load(
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
        blocks: &dyn BlockRegistry,
    ) -> Result<Self, ContentError> {
        Self::from_json(TIER1_JSON, items, recipes, blocks)
    }

    /// The chemistry step: pump, electrolyzer and still. Install it next to [`Content::load`].
    pub fn load_chem(
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
        blocks: &dyn BlockRegistry,
    ) -> Result<Self, ContentError> {
        Self::from_json(CHEM1_JSON, items, recipes, blocks)
    }

    /// Key of a fluid id (1-based, as in [`Self::fluid_id`]).
    pub fn fluid_key(&self, id: u32) -> Option<&str> {
        self.fluids
            .get((id as usize).checked_sub(1)?)
            .map(String::as_str)
    }

    /// Fluid id for a key, if this content defines it.
    pub fn fluid_id(&self, key: &str) -> Option<u32> {
        self.fluids
            .iter()
            .position(|f| f == key)
            .map(|i| i as u32 + 1)
    }

    pub fn from_json(
        text: &str,
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
        blocks: &dyn BlockRegistry,
    ) -> Result<Self, ContentError> {
        let d: Tier1 = serde_json::from_str(text).map_err(|e| ContentError(e.to_string()))?;
        Self::from_def(d, items, recipes, blocks, FLUID_RECIPE_BASE)
    }

    pub(crate) fn from_def(
        d: Tier1,
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
        blocks: &dyn BlockRegistry,
        fluid_base: u32,
    ) -> Result<Self, ContentError> {
        let block = |name: &str| {
            blocks
                .lookup(name)
                .ok_or_else(|| ContentError(format!("unknown block {name}")))
        };
        let item = |key: &str| {
            items
                .id(key)
                .map(|i| i.0)
                .ok_or_else(|| ContentError(format!("unknown item {key}")))
        };
        let mut out = Content {
            cables: vec![],
            generators: vec![],
            transformers: vec![],
            lines: Default::default(),
            bus: vec![],
            liquids: vec![],
            manual: vec![],
            fluid_generators: vec![],
            storages: vec![],
            machines: vec![],
            warmups: vec![],
            bulks: vec![],
            world_inputs: vec![],
            controlled: vec![],
            recipes: BTreeMap::new(),
            fluids: d.fluids.clone(),
            skipped: vec![],
            unmade: vec![],
        };
        let fluid = |key: &str| {
            d.fluids
                .iter()
                .position(|f| f == key)
                .map(|i| i as u32 + 1)
                .ok_or_else(|| ContentError(format!("unknown fluid {key}")))
        };
        for c in &d.cables {
            let kind = CableKind {
                rated_tier: c.tier,
                capacity: c.capacity,
            };
            out.cables.push((block(&c.block)?, kind));
            out.lines.cable(c, block(&c.block)?);
        }
        for name in &d.diodes {
            out.lines.diodes.push(block(name)?);
        }
        out.lines.mechanical(&d.shafts, &d.gearboxes, &block)?;
        for g in &d.generators {
            let fuel = match &g.fuel {
                None => None,
                Some(f) => {
                    let mut values = Vec::new();
                    for (key, units) in &f.items {
                        values.push((item(key)?, units * MILLI));
                    }
                    Some(FuelSpec {
                        tank: f.tank_units * MILLI,
                        values,
                    })
                }
            };
            let kind = GeneratorKind {
                tier: g.tier,
                width: g.width,
                max_output: g.max_output,
                priority: g.priority,
                fuel,
                free: crate::content_fluid_gen::free_model(g.free.as_deref())?,
            };
            if let Some(n) = g.turn_units {
                out.manual.push((block(&g.block)?, n * MILLI));
            }
            out.generators.push((block(&g.block)?, kind));
        }
        out.add_fluid_generators(&d.fluid_generators, &block, &fluid)?;
        out.liquids = d
            .liquids
            .iter()
            .map(|n| block(n))
            .collect::<Result<_, _>>()?;
        for t in &d.transformers {
            out.transformers.push((block(&t.block)?, t.high_tier));
        }
        out.add_bus(&d.bus, &block)?;
        for s in &d.storages {
            let charge = match s.charge.as_str() {
                "free_only" => ChargeMode::FreeOnly,
                "any" => ChargeMode::Any,
                other => return err(format!("unknown charge mode {other}")),
            };
            let kind = StorageKind {
                tier: s.tier,
                width: s.width,
                capacity: s.capacity_units * MILLI,
                leak: s.leak,
                charge,
                priority: s.priority,
            };
            out.storages.push((block(&s.block)?, kind));
        }
        for m in &d.machines {
            let id = block(&m.block)?;
            let kind = MachineKind {
                tier: m.tier,
                slots: m.slots,
                width: m.width,
                input_cap: m.input_cap,
                output_cap: m.output_cap,
                tanks_in: m.tanks_in.clone(),
                tanks_out: m.tanks_out.clone(),
            };
            out.machines.push((id, kind));
            out.record_machine_traits(id, m)?;
            let mut list = machine_recipes(recipes, &m.station, m.tier)?;
            for extra in &m.also {
                list.extend(machine_recipes(recipes, extra, m.tier)?);
            }
            for (n, r) in d.fluid_recipes.iter().enumerate() {
                if r.station != m.station
                    || !crate::content_unmade::known(r, items, &mut out.unmade)
                {
                    continue;
                }
                if r.time_ms == 0 || u64::from(r.energy) * MILLI % u64::from(r.time_ms) != 0 {
                    return err(format!("fluid recipe {}: energy is not whole power", r.key));
                }
                let side = |v: &[(String, u32)]| -> Result<Vec<(u32, u32)>, ContentError> {
                    v.iter().map(|(k, ml)| Ok((fluid(k)?, *ml))).collect()
                };
                list.push(Recipe {
                    id: fluid_base + n as u32,
                    min_tier: m.tier,
                    inputs: r
                        .items
                        .iter()
                        .map(|(k, n)| Ok((item(k)?, *n)))
                        .collect::<Result<_, ContentError>>()?,
                    outputs: r
                        .item_outputs
                        .iter()
                        .map(|(k, n)| Ok((item(k)?, *n)))
                        .collect::<Result<_, ContentError>>()?,
                    fluids: FluidIo {
                        inputs: side(&r.inputs)?,
                        outputs: side(&r.outputs)?,
                        source: r.source,
                    },
                    modes: vec![Mode {
                        duration_ms: u64::from(r.time_ms),
                        power: u64::from(r.energy) * MILLI / u64::from(r.time_ms),
                    }],
                });
            }
            out.recipes.insert(id, list);
        }
        Ok(out)
    }

    /// Register every block kind. Call once on a fresh factory.
    pub fn install(&self, factory: &mut Factory) {
        self.cables
            .iter()
            .for_each(|&(b, k)| factory.cables.register(b, k));
        self.lines.install(factory);
        self.machines
            .iter()
            .for_each(|(b, k)| factory.machines.register(*b, k.clone()));
        self.install_machine_traits(factory);
        self.install_site_blocks(factory);
        for (b, k) in &self.generators {
            factory.power.register_generator(*b, k.clone());
        }
        self.storages
            .iter()
            .for_each(|&(b, k)| factory.power.register_storage(b, k));
    }

    /// Recipes the machine block can run, in table order.
    pub fn recipes_for(&self, block: BlockId) -> &[Recipe] {
        self.recipes.get(&block).map_or(&[], |v| v.as_slice())
    }
}
