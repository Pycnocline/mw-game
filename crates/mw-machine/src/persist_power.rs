//! Saving generator fuel and storage charge through `mw-save`'s [`Persist`] interface.

use crate::factory::Factory;
use mw_save::{decode_entries, encode_entries, Persist, Reader, Writer};
use mw_world::BlockPos;

const VERSION: u8 = 1;

/// Domain for generator fuel and storage charge.
pub const POWER_DOMAIN: &str = "power-blocks";

/// Saves generator fuel and storage charge, by block position.
pub struct PowerSave<'a> {
    pub factory: &'a mut Factory,
}

impl Persist for PowerSave<'_> {
    fn domain(&self) -> &'static str {
        POWER_DOMAIN
    }

    fn save_state(&self) -> Vec<u8> {
        encode_entries(&self.entries())
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut parked = Vec::new();
        for (pos, data) in decode_entries(bytes)? {
            let mut r = Reader::new(&data);
            if r.u8()? != VERSION {
                return Err("电力方块状态版本不认识".into());
            }
            parked.push((pos, r.u64()?));
        }
        // Blocks already in the factory keep their live level; the world just
        // loaded them, so the saved one is parked for the next block at that spot.
        for (pos, energy) in parked {
            self.factory.power.park(pos, energy);
        }
        Ok(())
    }
}

impl PowerSave<'_> {
    /// 每个储能或发电方块一条 `(位置, 电量字节)`，含停放的。
    pub(crate) fn entries(&self) -> Vec<(BlockPos, Vec<u8>)> {
        let f = &*self.factory;
        let mut entries: Vec<(BlockPos, Vec<u8>)> = f
            .power
            .energy_levels(f.plant.grid())
            .into_iter()
            .map(|(p, e)| (p, Writer::new().u8(VERSION).u64(e).finish()))
            .collect();
        entries.extend(
            f.power
                .parked()
                .map(|(p, e)| (*p, Writer::new().u8(VERSION).u64(*e).finish())),
        );
        entries
    }
}
