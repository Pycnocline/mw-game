//! Registry entries for the non-terrain blocks of the default pack: machines,
//! connectors and furniture. Names match `assets/packs/default/blocks.json`, so the
//! renderer finds each block's look by name. Texture slots are logical numbers,
//! one per distinct face look.

use crate::block::{BlockDef, BlockId, BlockRegistry, Registry};
use crate::state::StateKind;

/// Slots a block needs: `Cube` one, `Capped` side and top, `Faced` side, front and top.
#[derive(Clone, Copy)]
enum Look {
    Cube,
    Capped,
    Faced,
}

struct Spec {
    name: &'static str,
    look: Look,
    solid: bool,
    opaque: bool,
    usable: bool,
}

const fn spec(name: &'static str, look: Look, solid: bool, opaque: bool, usable: bool) -> Spec {
    Spec {
        name,
        look,
        solid,
        opaque,
        usable,
    }
}

const BLOCKS: &[Spec] = &[
    spec("planks", Look::Cube, true, true, false),
    spec("panel", Look::Cube, true, true, false),
    spec("glass", Look::Cube, true, false, false),
    spec("torch", Look::Cube, false, false, false),
    // Thin connectors: selectable and solid to the player, never hiding neighbours.
    spec("wire", Look::Cube, true, false, false),
    spec("cable", Look::Cube, true, false, false),
    // Tiered cables share the plain cable's look until the pack gives them their own.
    spec("cable_t1", Look::Cube, true, false, false),
    spec("cable_t2", Look::Cube, true, false, false),
    spec("cable_t3", Look::Cube, true, false, false),
    spec("cable_t4", Look::Cube, true, false, false),
    spec("cable_t5", Look::Cube, true, false, false),
    spec("cable_t6", Look::Cube, true, false, false),
    spec("cable_t7", Look::Cube, true, false, false),
    spec("cable_t0", Look::Cube, true, false, false),
    spec("pipe", Look::Cube, true, false, false),
    spec("fluid_pipe", Look::Cube, true, false, false),
    spec("pipe_t0", Look::Cube, true, false, false),
    spec("pipe_t1", Look::Cube, true, false, false),
    spec("pipe_t2", Look::Cube, true, false, false),
    spec("pipe_t3", Look::Cube, true, false, false),
    spec("pipe_t4", Look::Cube, true, false, false),
    spec("pipe_t5", Look::Cube, true, false, false),
    spec("pipe_t6", Look::Cube, true, false, false),
    spec("pipe_t7", Look::Cube, true, false, false),
    spec("fluid_pipe_t0", Look::Cube, true, false, false),
    spec("fluid_pipe_t1", Look::Cube, true, false, false),
    spec("fluid_pipe_t2", Look::Cube, true, false, false),
    spec("fluid_pipe_t3", Look::Cube, true, false, false),
    spec("fluid_pipe_t4", Look::Cube, true, false, false),
    spec("fluid_pipe_t5", Look::Cube, true, false, false),
    spec("fluid_pipe_t6", Look::Cube, true, false, false),
    spec("fluid_pipe_t7", Look::Cube, true, false, false),
    spec("workbench", Look::Capped, true, true, true),
    spec("furnace", Look::Faced, true, true, true),
    spec("chest", Look::Faced, true, true, true),
    spec("chest_copper", Look::Faced, true, true, true),
    spec("chest_iron", Look::Faced, true, true, true),
    spec("generator", Look::Faced, true, true, true),
    spec("press", Look::Faced, true, true, true),
    spec("crusher", Look::Faced, true, true, true),
    spec("lathe_t1", Look::Faced, true, true, true),
    spec("wire_drawer_t1", Look::Faced, true, true, true),
    spec("former_t1", Look::Faced, true, true, true),
    spec("assembler", Look::Faced, true, true, true),
    spec("warehouse", Look::Faced, true, true, true),
    spec("solar_panel_t1", Look::Capped, true, false, false),
    spec("water_pump_t1", Look::Faced, true, true, true),
    spec("electrolyzer_t1", Look::Faced, true, true, true),
    spec("still_t1", Look::Faced, true, true, true),
    spec("fractionator_t2", Look::Faced, true, true, true),
    spec("fractionator_t3", Look::Faced, true, true, true),
    spec("cooling_rack", Look::Faced, true, true, true),
    spec("cooler_t2", Look::Faced, true, true, true),
    spec("smelting_furnace_t1", Look::Faced, true, true, true),
    spec("tank", Look::Capped, true, true, true),
    spec("battery", Look::Capped, true, true, true),
];

/// Blocks that glow: name, light level and colour. Matches the `light` entries of
/// the default pack, which the tests check. Everything else gives off no light.
pub(crate) const GLOW: &[(&str, u8, [u8; 3])] = &[
    ("torch", 14, [0xff, 0xb2, 0x5a]),
    ("generator", 5, [0xff, 0xb2, 0x5a]),
    ("battery", 2, [0xff, 0xb2, 0x5a]),
    ("furnace", 8, [0xff, 0x9a, 0x4a]),
    ("press", 4, [0x5a, 0xd8, 0xe8]),
    ("crusher", 4, [0x5a, 0xd8, 0xe8]),
    ("assembler", 4, [0x5a, 0xd8, 0xe8]),
    ("lathe_t1", 4, [0x5a, 0xd8, 0xe8]),
    ("wire_drawer_t1", 4, [0x5a, 0xd8, 0xe8]),
    ("former_t1", 4, [0x5a, 0xd8, 0xe8]),
    ("warehouse", 3, [0xa6, 0x8c, 0xf4]),
    ("water_pump_t1", 3, [0x5a, 0xd8, 0xc8]),
    ("electrolyzer_t1", 4, [0x5a, 0xd8, 0xe8]),
    ("still_t1", 4, [0xff, 0xb2, 0x5a]),
    ("fractionator_t2", 4, [0xff, 0xb2, 0x5a]),
    ("fractionator_t3", 4, [0xff, 0xb2, 0x5a]),
    ("cooling_rack", 2, [0x5a, 0xd8, 0xe8]),
    ("cooler_t2", 3, [0x82, 0xd2, 0xd4]),
    ("smelting_furnace_t1", 7, [0xff, 0x9a, 0x4a]),
];

/// Names registered by [`register_machine_blocks`], in order.
pub fn machine_block_names() -> impl Iterator<Item = String> {
    BLOCKS.iter().flat_map(|s| names_of(s.name))
}

/// `(name, level, colour)` of every glowing block, names with the `base:` prefix.
pub fn machine_block_glow() -> impl Iterator<Item = (String, u8, [u8; 3])> {
    GLOW.iter()
        .flat_map(|&(n, l, c)| names_of(n).into_iter().map(move |n| (n, l, c)))
}

/// The registry names a spec stands for: one, or the five variants of the torch (`base:torch_north` and so on).
fn names_of(name: &str) -> Vec<String> {
    if name != "torch" {
        return vec![format!("base:{name}")];
    }
    ["north", "east", "south", "west", "floor"]
        .map(|l| format!("base:torch_{l}"))
        .to_vec()
}

fn next_slot(reg: &Registry) -> u32 {
    let all = (0..reg.len()).filter_map(|i| reg.def(BlockId(i as u32)));
    all.flat_map(|d| d.textures).max().map_or(1, |t| t + 1)
}

/// Register the machine, connector and furniture blocks. Call after the terrain
/// palette so slots continue where it stopped. Fails on a duplicate name.
pub fn register_machine_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let mut slot = next_slot(reg);
    let mut ids = Vec::new();
    for s in BLOCKS {
        // Order is +x, -x, +y, -y, +z, -z, and the front looks along +z.
        let (textures, used) = match s.look {
            Look::Cube => ([slot; 6], 1),
            Look::Capped => ([slot, slot, slot + 1, slot + 1, slot, slot], 2),
            Look::Faced => ([slot, slot, slot + 2, slot + 2, slot + 1, slot], 3),
        };
        let mut def = BlockDef::solid(&format!("base:{}", s.name), slot);
        def.textures = textures;
        (def.solid, def.opaque, def.usable) = (s.solid, s.opaque, s.usable);
        // 火把靠着一面站住，那一侧的支撑被挖走就掉成物品。
        def.needs_support = s.name == "torch";
        if let Some(&(_, level, color)) = GLOW.iter().find(|g| g.0 == s.name) {
            (def.emission, def.emission_color) = (level, color);
        }
        if s.name == "torch" {
            // 五个变体：贴北、东、南、西面的墙和立在地面，名称见 `crate::mount`。
            def.name = "base:torch_north".into();
            let first = reg.register_stateful(def, StateKind::Mounted)?;
            ids.extend((0..StateKind::Mounted.variants()).map(|i| BlockId(first.0 + i as u32)));
        } else {
            ids.push(reg.register(def)?);
        }
        slot += used;
    }
    Ok(ids)
}
