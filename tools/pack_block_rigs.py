"""Which blocks of the default pack stand in the world as a machine rig.

The block table names the rig, `models/rigs.json` holds the shapes. How many cells a machine takes
is the game's rule (`crates/mw-machine/src/machine_bodies.rs`); the client tests compare the two."""
import json

from gen_rigs import dump, rigs
from pack_rig_tiles import tiles

BLOCK_RIGS = {
    "press": "plate_bronze", "press_t2": "plate_iron", "press_t3": "plate_steam", "press_t4": "plate_electric",
    "crusher": "crusher", "smelting_furnace_t1": "kiln", "assembler_t4": "assembler", "lathe_t3": "lathe_1",
    "steam_engine_t2": "steam_generator", "wind_hub": "windmill",
    "assembler": "assembly_bench", "assembler_t2": "assembly_bench_iron", "assembler_t3": "assembly_turret",
    "alloyer_t1": "alloy_hearth", "alloyer_t2": "alloy_hearth_iron", "alloyer_t3": "alloy_foundry", "alloyer_t4": "arc_furnace",
    "steel_coke_oven_t3": "coke_oven", "steel_blast_furnace_t3": "blast_furnace", "steel_converter_t3": "converter",
    "steel_strand_caster_t3": "strand_caster", "steel_rolling_mill_t3": "rolling_mill",
    "press_t5": "mill_stand", "mill_stand": "mill_stand",
    "mill_furnace": "mill_furnace", "mill_cooling": "mill_cooling", "mill_coiler": "mill_coiler",
    "works_blast_furnace": "works_blast_furnace", "works_hot_stoves": "works_hot_stoves", "works_converter": "works_converter",
    "works_slab_caster": "works_slab_caster", "works_coke_ovens": "works_coke_ovens",
    "crystal_puller_t5": "crystal_puller", "wafer_saw_t5": "wire_saw", "wafer_saw_t6": "wire_saw",
    "wafer_saw_t7": "wire_saw", "wafer_cleaner_t5": "wash_bench", "wafer_implanter_t5": "implanter",
    "film_coater_t5": "tube_furnace", "wafer_stepper_t5": "exposure_machine", "wafer_stepper_t6": "exposure_machine",
    "wafer_stepper_t7": "exposure_machine", "wafer_etcher_t5": "etch_cluster", "wafer_etcher_t6": "etch_cluster",
    "wafer_etcher_t7": "etch_cluster", "frame_stamper_t5": "frame_stamper", "die_bonder_t5": "die_bonder",
    "wire_bonder_t5": "wire_bonder", "mold_press_t5": "mold_press", "trim_tester_t5": "trim_tester",
    "flip_bonder_t6": "flip_bonder", "stack_bonder_t7": "stack_bonder",
    "battery_mixer_t5": "battery_mixer",
    "battery_coater_t5": "battery_coater",
    "battery_calender_t5": "battery_calender",
    "battery_slitter_t5": "battery_slitter",
    "battery_winder_t5": "battery_winder",
    "battery_filler_t5": "battery_filler",
    "battery_formation_t5": "battery_formation",
    "battery_packer_t5": "battery_packer",
    "assembler_t5": "assembly_line", "assembler_t6": "assembly_line", "assembler_t7": "assembly_line",
    "alloyer_t5": "vacuum_furnace",
    "refinery_atmos_tower_t4": "refinery_atmos",
    "refinery_vacuum_tower_t4": "refinery_vacuum",
    "refinery_cracker_t4": "refinery_cracker",
    "refinery_reformer_t4": "refinery_reformer",
    "refinery_polymerizer_t4": "refinery_polymerizer",
    "refinery_flare_t4": "refinery_flare",
    "refinery_rubber_reactor_t4": "refinery_rubber",
    "refinery_extractor_t4": "refinery_extractor",
    "refinery_paint_mixer_t4": "refinery_paint",
    "pump_rig_t1": "pump_rig_1",
    "pump_rig_t2": "pump_rig_2",
    "pump_rig_t3": "pump_rig_3",
    "crusher_t2": "stamp_mill", "crusher_t3": "jaw_crusher", "crusher_t4": "ball_mill", "crusher_t5": "grinding_mill",
    "lathe_t1": "small_lathe_bronze", "lathe_t2": "small_lathe_iron", "lathe_t4": "turning_centre", "lathe_t5": "vertical_lathe",
    "wire_drawer_t1": "wire_bench_bronze", "wire_drawer_t2": "wire_bench_iron", "wire_drawer_t3": "bull_block", "wire_drawer_t4": "multi_block",
    "wire_drawer_t5": "wire_line", "former_t1": "screw_press_bronze", "former_t2": "screw_press_iron", "former_t3": "cam_press",
    "former_t4": "roll_former", "former_t5": "tube_mill",
    "washer_t1": "wash_cradle", "washer_t2": "log_washer", "washer_t3": "trommel", "washer_t4": "flotation_bank",
    "separator_t3": "magnet_drum", "separator_t4": "belt_separator", "separator_t5": "ring_magnet", "separator_t6": "ring_magnet",
    "recycler_t2": "scrap_baler", "recycler_t3": "scrap_shear", "recycler_t4": "shredder", "recycler_t5": "recycling_line",
    "mixer_t1": "mixing_tub", "mixer_t2": "tumbler", "mixer_t3": "edge_runner", "mixer_t4": "v_blender",
    "centrifuge_t1": "sling_spinner", "centrifuge_t2": "basket_spinner", "centrifuge_t3": "hung_centrifuge", "centrifuge_t4": "decanter",
    **{f"voyage_{part}": f"voyage_{part}" for part in (
        "console", "hull", "nose", "tank", "pad", "drill", "mast", "strut", "cargo_console", "rail", "pod", "beacon")},
}
# The steel running along a finished plate line; `client/play/src/rig_stands/lines.rs` picks by length.
STRIPS = ("mill_strip_1", "mill_strip_2", "mill_strip_3")
# The moving parts of finished power plants, placed by `client/play/src/rig_stands/spectacles.rs`.
LOOSE = (*STRIPS, "turbine_rotor", "refuel_bridge")


def _shapes():
    every = rigs()
    return {name: every[name] for name in sorted({*BLOCK_RIGS.values(), *LOOSE})}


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
    path.write_text(dump(_shapes()), encoding="utf-8")
