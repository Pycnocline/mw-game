//! Hand-set states of the power line: which line switches are open, which one-way valves are flipped and the tier of each
//! creative source and priority controller. Own domain, so saves without either are unchanged.

use crate::factory::Factory;
use mw_save::{decode_entries, encode_entries, Persist, Reader, Writer};
use mw_world::BlockPos;

const VERSION: u8 = 2;
const OPEN_SWITCH: u8 = 0;
const CREATIVE_TIER: u8 = 1;
const FLIPPED_DIODE: u8 = 2;
const CONTROLLER: u8 = 3;

/// Domain for open switches and creative source tiers.
pub const LINE_STATES_DOMAIN: &str = "line-states";

/// Saves one entry per open switch and per hand-set creative source.
pub struct LineStatesSave<'a> {
    pub factory: &'a mut Factory,
}

impl<'a> LineStatesSave<'a> {
    /// Save or load the line states of `factory`.
    pub fn new(factory: &'a mut Factory) -> Self {
        Self { factory }
    }
}

impl Persist for LineStatesSave<'_> {
    fn domain(&self) -> &'static str {
        LINE_STATES_DOMAIN
    }

    fn save_state(&self) -> Vec<u8> {
        let entry = |kind, tier| Writer::new().u8(VERSION).u8(kind).u8(tier).finish();
        let mut entries: Vec<(BlockPos, Vec<u8>)> = Vec::new();
        for p in self.factory.cables.open_switches() {
            entries.push((p, entry(OPEN_SWITCH, 0)));
        }
        for p in self.factory.cables.flipped_diodes() {
            entries.push((p, entry(FLIPPED_DIODE, 0)));
        }
        for (p, t) in self.factory.power.creative_tiers() {
            entries.push((p, entry(CREATIVE_TIER, t)));
        }
        for (p, v) in self.factory.power.controller_settings() {
            entries.push((p, entry(CONTROLLER, v)));
        }
        encode_entries(&entries)
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut rows = Vec::new();
        for (pos, data) in decode_entries(bytes)? {
            let mut r = Reader::new(&data);
            if r.u8()? != VERSION {
                return Err("线路状态版本不认识".into());
            }
            rows.push((pos, r.u8()?, r.u8()?));
        }
        // Blocks appear as their chunks stream in; the state is kept by position until then.
        for (pos, kind, tier) in rows {
            match kind {
                OPEN_SWITCH => self.factory.cables.restore_open_switch(pos),
                FLIPPED_DIODE => self.factory.cables.restore_flipped_diode(pos),
                CREATIVE_TIER => self.factory.restore_creative_tier(pos, tier),
                CONTROLLER => self.factory.restore_controller(pos, tier),
                _ => return Err("线路状态种类不认识".into()),
            }
        }
        self.factory.rewire_all();
        Ok(())
    }
}
