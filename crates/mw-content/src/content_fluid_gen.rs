//! 烧流体的发电机：方块同时是带一个输入罐的机器和一个发电源，管线像接机器一样接它。

use crate::content::{Content, ContentError};
use crate::data::FluidGeneratorDef;
use mw_machine::{FluidFuel, GeneratorKind, MachineKind};
use mw_world::BlockId;

/// 发电机内留存的燃料缓冲：满功率十秒，其余留在罐里。
const BUFFER_SECONDS: u64 = 10;
/// 毫单位每单位。
const MILLI: u64 = 1000;

impl Content {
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
            let fuel = FluidFuel {
                values,
                buffer: g.max_output * BUFFER_SECONDS * MILLI,
            };
            let id = block(&g.block)?;
            let machine = MachineKind {
                tier: g.tier,
                slots: 1,
                width: g.width,
                input_cap: 0,
                output_cap: 0,
                tanks_in: vec![g.tank_ml],
                tanks_out: vec![],
            };
            self.machines.push((id, machine));
            self.fluid_generators.push((id, kind, fuel));
        }
        Ok(())
    }
}
