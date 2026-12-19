//! Registry entries for the vault network blocks: storage racks, ports, terminals,
//! processors, tunnels, workshop machines, ores and decor. Names match
//! `assets/packs/default/blocks.json`, so the renderer finds each look by name.
//! The rows live in `vault_table.rs`, generated from the catalog in `tools/`.

use crate::vault_table::ROWS;
pub(crate) use mw_world::TextureLayout as Look;
use mw_world::{BlockId, Registry};

pub(crate) struct Row {
    name: &'static str,
    look: Look,
    solid: bool,
    opaque: bool,
    usable: bool,
    emission: u8,
    break_ms: u32,
}

impl Row {
    pub(crate) const fn new(
        name: &'static str,
        look: Look,
        solid: bool,
        opaque: bool,
        usable: bool,
        emission: u8,
        break_ms: u32,
    ) -> Self {
        Self {
            name,
            look,
            solid,
            opaque,
            usable,
            emission,
            break_ms,
        }
    }
}

/// Names registered by [`register_vault_blocks`], with the `base:` prefix, in order.
pub fn vault_block_names() -> impl Iterator<Item = String> {
    ROWS.iter().map(|r| format!("base:{}", r.name))
}

/// Register the vault blocks. Call after the terrain palette so slots continue where
/// it stopped. Fails on a duplicate name, so calling it twice is an error.
pub fn register_vault_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let mut slots = reg.texture_slots();
    let mut ids = Vec::with_capacity(ROWS.len());
    for r in ROWS {
        let mut def = slots.solid(&format!("base:{}", r.name), r.look)?;
        (def.solid, def.opaque, def.usable) = (r.solid, r.opaque, r.usable);
        def.emission = r.emission;
        def.break_ms = r.break_ms;
        ids.push(reg.register(def)?);
    }
    Ok(ids)
}
