//! 烧流体的发电机：方块同时是带一个输入罐的机器和一个发电源，管线像接机器一样接它。

use crate::content::{Content, ContentError};
use crate::data::{FluidGeneratorDef, ReagentDef};
use mw_machine::{FluidFuel, FreeModel, GeneratorKind, MachineKind};
use mw_world::BlockId;

/// 发电机内留存的燃料缓冲：满功率十秒，其余留在罐里。
const BUFFER_SECONDS: u64 = 10;
/// 毫单位每单位。
const MILLI: u64 = 1000;

impl Content {
    /// Register transformers, liquids and fluid-burning generators.
    pub(crate) fn install_site_blocks(&self, factory: &mut mw_machine::Factory) {
        self.liquids
            .iter()
            .for_each(|&b| factory.power.register_liquid(b));
        for &(b, mu) in &self.manual {
            factory.power.register_manual(b, mu);
        }
        for &(b, tier) in &self.transformers {
            factory.cables.register_transformer(b, tier);
        }
        // 水车和风轮没接线时直接带动挨着的一台机器。
        for (b, k) in &self.generators {
            if matches!(k.free, Some(FreeModel::Flow { .. } | FreeModel::Wind)) {
                factory.cables.register_direct_drive(*b);
            }
        }
        for &(b, kind) in &self.bus {
            factory.register_bus_block(b, kind);
        }
        for (b, k, f) in &self.fluid_generators {
            factory
                .power
                .register_fluid_generator(*b, k.clone(), f.clone());
        }
    }

    pub(crate) fn add_fluid_generators(
        &mut self,
        defs: &[FluidGeneratorDef],
        block: &dyn Fn(&str) -> Result<BlockId, ContentError>,
        fluid: &dyn Fn(&str) -> Result<u32, ContentError>,
    ) -> Result<(), ContentError> {
        for g in defs {
            let mut values = Vec::new();
            for (key, per_ml) in &g.fuels {
                values.push((fluid(key)?, *per_ml));
            }
            let kind = GeneratorKind {
                tier: g.tier,
                width: g.width,
                max_output: g.max_output,
                priority: g.priority,
                fuel: None,
                free: None,
            };
            let reagent = |r: &Option<ReagentDef>| -> Result<_, ContentError> {
                r.as_ref()
                    .map(|r| Ok((fluid(&r.fluid)?, r.permille)))
                    .transpose()
            };
            let fuel = FluidFuel {
                values,
                buffer: g.max_output * BUFFER_SECONDS * MILLI,
                oxidizer: reagent(&g.oxidizer)?,
                product: reagent(&g.product)?,
            };
            let mut tanks_in = vec![g.tank_ml];
            if g.oxidizer.is_some() {
                tanks_in.push(g.tank_ml);
            }
            let id = block(&g.block)?;
            let machine = MachineKind {
                tier: g.tier,
                slots: 1,
                width: g.width,
                input_cap: 0,
                output_cap: 0,
                tanks_in,
                tanks_out: if g.product.is_some() {
                    vec![g.out_ml]
                } else {
                    vec![]
                },
            };
            self.machines.push((id, machine));
            self.fluid_generators.push((id, kind, fuel));
        }
        Ok(())
    }
}

/// `flow:N/D` as units per liquid cell.
fn flow_model(text: &str) -> Result<FreeModel, ContentError> {
    let parsed = text.strip_prefix("flow:").and_then(|r| r.split_once('/'));
    match parsed.map(|(n, d)| (n.parse::<u32>(), d.parse::<u32>())) {
        Some((Ok(num), Ok(den))) if den > 0 => Ok(FreeModel::Flow { num, den }),
        _ => Err(ContentError(format!("bad flow model {text}"))),
    }
}

/// A generator's `free` field: none, `sun`, `wind`, `constant`, or `flow:N/D`.
pub(crate) fn free_model(text: Option<&str>) -> Result<Option<FreeModel>, ContentError> {
    match text {
        None => Ok(None),
        Some("sun") => Ok(Some(FreeModel::Sun)),
        Some("wind") => Ok(Some(FreeModel::Wind)),
        Some("constant") => Ok(Some(FreeModel::Constant)),
        Some(other) if other.starts_with("flow:") => flow_model(other).map(Some),
        Some(other) => Err(ContentError(format!("unknown free model {other}"))),
    }
}

/// Parse a machine's optional `world_input` field (`water_surface` or `daylight`).
pub(crate) fn parse_world_input(
    text: Option<&str>,
) -> Result<Option<mw_machine::WorldInput>, ContentError> {
    match text {
        None => Ok(None),
        Some(key) => mw_machine::WorldInput::from_key(key)
            .map(Some)
            .ok_or_else(|| ContentError(format!("unknown world_input {key}"))),
    }
}

impl Content {
    /// Collect optional machine traits (warmup, bulk batching, world gates, valves).
    pub(crate) fn record_machine_traits(
        &mut self,
        id: BlockId,
        m: &crate::data::MachineDef,
    ) -> Result<(), ContentError> {
        if m.warmup_ms > 0 {
            self.warmups.push((id, m.warmup_ms));
        }
        if m.bulk > 1 {
            self.bulks.push((id, m.bulk));
        }
        if let Some(input) = parse_world_input(m.world_input.as_deref())? {
            self.world_inputs.push((id, input));
        }
        if m.controlled {
            self.controlled.push(id);
        }
        Ok(())
    }

    /// Register optional machine traits (warmup, bulk batching, world gates, valves).
    pub(crate) fn install_machine_traits(&self, factory: &mut mw_machine::Factory) {
        for &(b, ms) in &self.warmups {
            factory.machines.set_warmup(b, ms);
        }
        for &(b, n) in &self.bulks {
            factory.machines.set_bulk(b, n);
        }
        for &(b, input) in &self.world_inputs {
            factory.machines.set_world_input(b, input);
        }
        for &b in &self.controlled {
            factory.machines.set_controlled(b, true);
        }
    }
}
