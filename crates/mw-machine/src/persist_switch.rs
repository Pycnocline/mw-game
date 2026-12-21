//! Which line switches are open. Own domain, so saves without switches are unchanged.

use crate::factory::Factory;
use mw_save::{decode_entries, encode_entries, Persist, Reader, Writer};
use mw_world::BlockPos;

const VERSION: u8 = 1;

/// Domain for open line switches.
pub const SWITCH_STATES_DOMAIN: &str = "switch-states";

/// Saves the position of every open switch.
pub struct SwitchStatesSave<'a> {
    pub factory: &'a mut Factory,
}

impl<'a> SwitchStatesSave<'a> {
    /// Save or load the switch states of `factory`.
    pub fn new(factory: &'a mut Factory) -> Self {
        Self { factory }
    }
}

impl Persist for SwitchStatesSave<'_> {
    fn domain(&self) -> &'static str {
        SWITCH_STATES_DOMAIN
    }

    fn save_state(&self) -> Vec<u8> {
        let entries: Vec<(BlockPos, Vec<u8>)> = self
            .factory
            .cables
            .open_switches()
            .into_iter()
            .map(|p| (p, Writer::new().u8(VERSION).finish()))
            .collect();
        encode_entries(&entries)
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut open = Vec::new();
        for (pos, data) in decode_entries(bytes)? {
            if Reader::new(&data).u8()? != VERSION {
                return Err("线路开关版本不认识".into());
            }
            open.push(pos);
        }
        // Switches appear as their chunks stream in; an open one is kept by position.
        for pos in open {
            self.factory.cables.restore_open_switch(pos);
        }
        self.factory.rewire_all();
        Ok(())
    }
}
