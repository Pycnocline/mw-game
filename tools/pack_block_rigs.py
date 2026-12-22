"""Which blocks of the default pack stand in the world as a machine rig.

The block table names the rig, `models/rigs.json` holds the shapes. How many cells a machine takes
is the game's rule (`crates/mw-machine/src/machine_bodies.rs`); the client tests compare the two."""
import json

from gen_rigs import rigs, tidy
from pack_rig_tiles import tiles

BLOCK_RIGS = {
    "press": "plate_bronze", "press_t2": "plate_iron", "press_t3": "plate_steam", "press_t4": "plate_electric",
    "crusher": "crusher", "smelting_furnace_t1": "kiln", "assembler_t4": "assembler", "lathe_t3": "lathe_1",
    "steam_engine_t2": "steam_generator",
    "steel_coke_oven_t3": "coke_oven", "steel_blast_furnace_t3": "blast_furnace", "steel_converter_t3": "converter",
    "steel_strand_caster_t3": "strand_caster", "steel_rolling_mill_t3": "rolling_mill",
    "press_t5": "mill_stand", "mill_stand": "mill_stand",
    "mill_furnace": "mill_furnace", "mill_cooling": "mill_cooling", "mill_coiler": "mill_coiler",
    "works_blast_furnace": "works_blast_furnace", "works_hot_stoves": "works_hot_stoves", "works_converter": "works_converter",
    "works_slab_caster": "works_slab_caster", "works_coke_ovens": "works_coke_ovens",
}
# The steel running along a finished plate line; `client/play/src/rig_stands/lines.rs` picks by length.
STRIPS = ("mill_strip_1", "mill_strip_2", "mill_strip_3")


def _shapes():
    every = rigs()
    return {name: every[name] for name in sorted({*BLOCK_RIGS.values(), *STRIPS})}


def rig_block_tiles():
    """The tiles the shipped rigs use."""
    used = {t for rig in _shapes().values() for g in rig["groups"] for s in g["solids"] for t in s["tex"].values()}
    return {name: image for name, image in tiles().items() if name in used}


def with_rigs(table):
    """The block table with the rig of each machine that has one."""
    return {name: {**entry, "rig": BLOCK_RIGS[name.removeprefix("base:")]} if name.removeprefix("base:") in BLOCK_RIGS else entry
            for name, entry in table.items()}


def write_rigs(out):
    path = out / "models" / "rigs.json"
    path.write_text(json.dumps(tidy(_shapes()), sort_keys=True, separators=(",", ":")) + "\n", encoding="utf-8")
