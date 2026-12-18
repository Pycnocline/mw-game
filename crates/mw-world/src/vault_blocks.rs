//! Registry entries for the vault network blocks: storage racks, ports, terminals,
//! processors, tunnels, workshop machines, ores and decor. Names match
//! `assets/packs/default/blocks.json`, so the renderer finds each look by name.
//! The rows live in `vault_table.rs`, generated from the catalog in `tools/`.

use crate::block::{BlockDef, BlockId, BlockRegistry, Registry};
use crate::vault_table::ROWS;

/// Slots a block needs: `Cube` one, `Capped` side and top, `Faced` side, front and top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Look {
    Cube,
    Capped,
    Faced,
}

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

fn next_slot(reg: &Registry) -> u32 {
    let all = (0..reg.len()).filter_map(|i| reg.def(BlockId(i as u32)));
    all.flat_map(|d| d.textures).max().map_or(1, |t| t + 1)
}

/// Register the vault blocks. Call after the terrain palette so slots continue where
/// it stopped. Fails on a duplicate name, so calling it twice is an error.
pub fn register_vault_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let mut slot = next_slot(reg);
    let mut ids = Vec::with_capacity(ROWS.len());
    for r in ROWS {
        // Order is +x, -x, +y, -y, +z, -z, and the front looks along +z.
        let (textures, used) = match r.look {
            Look::Cube => ([slot; 6], 1),
            Look::Capped => ([slot, slot, slot + 1, slot + 1, slot, slot], 2),
            Look::Faced => ([slot, slot, slot + 2, slot + 2, slot + 1, slot], 3),
        };
        let mut def = BlockDef::solid(&format!("base:{}", r.name), slot);
        def.textures = textures;
        (def.solid, def.opaque, def.usable) = (r.solid, r.opaque, r.usable);
        def.emission = r.emission;
        def.break_ms = r.break_ms;
        ids.push(reg.register(def)?);
        slot += used;
    }
    Ok(ids)
}
