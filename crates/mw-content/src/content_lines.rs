//! Cables that do something beyond carrying power: switches, one-way valves and
//! meters. All of them are cable blocks or sit in a cable run.

use crate::data::CableDef;
use mw_machine::Factory;
use mw_world::BlockId;

#[derive(Default)]
pub(crate) struct LineParts {
    switches: Vec<BlockId>,
    pub(crate) diodes: Vec<BlockId>,
    meters: Vec<BlockId>,
}

impl LineParts {
    /// Note what a cable entry is besides a cable.
    pub(crate) fn cable(&mut self, def: &CableDef, block: BlockId) {
        if def.switch {
            self.switches.push(block);
        }
        if def.meter {
            self.meters.push(block);
        }
    }

    pub(crate) fn install(&self, factory: &mut Factory) {
        for &b in &self.switches {
            factory.cables.register_switch(b);
        }
        for &b in &self.diodes {
            factory.cables.register_diode(b);
        }
        for &b in &self.meters {
            factory.cables.register_meter(b);
        }
    }
}
