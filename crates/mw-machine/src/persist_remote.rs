//! Which remote stations are paired. Own domain, so saves without remote
//! links are unchanged and a world with none writes an empty one.

use crate::factory::Factory;
use mw_save::{decode_entries, encode_entries, Persist, Reader, Writer};
use mw_world::BlockPos;

const VERSION: u8 = 1;

/// Domain for remote station pairs.
pub const REMOTE_LINKS_DOMAIN: &str = "remote-links";

/// Saves every pair once, keyed by its lower end.
pub struct RemoteLinksSave<'a> {
    pub factory: &'a mut Factory,
}

impl Persist for RemoteLinksSave<'_> {
    fn domain(&self) -> &'static str {
        REMOTE_LINKS_DOMAIN
    }

    fn save_state(&self) -> Vec<u8> {
        let entries: Vec<(BlockPos, Vec<u8>)> = self
            .factory
            .cables
            .remote_pairs()
            .into_iter()
            .map(|(a, b)| (a, Writer::new().u8(VERSION).pos(b).finish()))
            .collect();
        encode_entries(&entries)
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut pairs = Vec::new();
        for (a, data) in decode_entries(bytes)? {
            let mut r = Reader::new(&data);
            if r.u8()? != VERSION {
                return Err("远程输电配对版本不认识".into());
            }
            pairs.push((a, r.pos()?));
        }
        // Stations appear as their chunks stream in, so the pairs wait in the
        // map until both ends exist. A pair is kept even before its blocks load.
        for (a, b) in pairs {
            self.factory.cables.restore_pair(a, b);
        }
        self.factory.rewire_all();
        Ok(())
    }
}
