use crate::data::*;
use mw_items::{ItemRegistry, Kind, RecipeRegistry};
use mw_machine::{
    CableKind, Factory, FuelSpec, GeneratorKind, MachineKind, Mode, Recipe, StorageKind,
};
use mw_power::ChargeMode;
use mw_world::{BlockId, BlockRegistry};
use std::collections::BTreeMap;

pub const TIER1_JSON: &str = include_str!("../data/tier1.json");

/// Energy per unit, in milliunits.
const MILLI: u64 = 1000;

#[derive(Debug, PartialEq, Eq)]
pub struct ContentError(pub String);

impl std::fmt::Display for ContentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn err<T>(msg: String) -> Result<T, ContentError> {
    Err(ContentError(msg))
}

/// Resolved first-tier content, ready to register on a [`Factory`].
pub struct Content {
    cables: Vec<(BlockId, CableKind)>,
    generators: Vec<(BlockId, GeneratorKind)>,
    storages: Vec<(BlockId, StorageKind)>,
    machines: Vec<(BlockId, MachineKind)>,
    recipes: BTreeMap<BlockId, Vec<Recipe>>,
}

impl Content {
    pub fn load(
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
        blocks: &dyn BlockRegistry,
    ) -> Result<Self, ContentError> {
        Self::from_json(TIER1_JSON, items, recipes, blocks)
    }

    pub fn from_json(
        text: &str,
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
        blocks: &dyn BlockRegistry,
    ) -> Result<Self, ContentError> {
        let d: Tier1 = serde_json::from_str(text).map_err(|e| ContentError(e.to_string()))?;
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
            storages: vec![],
            machines: vec![],
            recipes: BTreeMap::new(),
        };
        for c in &d.cables {
            let kind = CableKind {
                rated_tier: c.tier,
                capacity: c.capacity,
            };
            out.cables.push((block(&c.block)?, kind));
        }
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
            };
            out.generators.push((block(&g.block)?, kind));
        }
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
            };
            out.machines.push((id, kind));
            out.recipes
                .insert(id, machine_recipes(recipes, &m.station, m.tier)?);
        }
        Ok(out)
    }

    /// Register every block kind. Call once on a fresh factory.
    pub fn install(&self, factory: &mut Factory) {
        self.cables
            .iter()
            .for_each(|&(b, k)| factory.cables.register(b, k));
        self.machines
            .iter()
            .for_each(|&(b, k)| factory.machines.register(b, k));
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

/// `Process` recipes of one station as machine recipes. Their `energy` is the
/// whole batch, so power is energy over time and must come out whole.
fn machine_recipes(
    reg: &RecipeRegistry,
    station: &str,
    tier: u8,
) -> Result<Vec<Recipe>, ContentError> {
    let mut out = Vec::new();
    for (index, r) in reg
        .all()
        .iter()
        .enumerate()
        .filter(|(_, r)| r.station == station)
    {
        let Kind::Process {
            inputs,
            time_ms,
            energy,
        } = &r.kind
        else {
            continue;
        };
        if *time_ms == 0 || u64::from(*energy) * MILLI % u64::from(*time_ms) != 0 {
            return err(format!(
                "recipe {}: energy {energy} over {time_ms} ms is not whole power",
                r.id
            ));
        }
        out.push(Recipe {
            id: index as u32,
            min_tier: tier,
            inputs: inputs.iter().map(|s| (s.item.0, s.count)).collect(),
            outputs: vec![(r.output.item.0, r.output.count)],
            fluids: Default::default(),
            modes: vec![Mode {
                duration_ms: u64::from(*time_ms),
                power: u64::from(*energy) * MILLI / u64::from(*time_ms),
            }],
        });
    }
    Ok(out)
}
