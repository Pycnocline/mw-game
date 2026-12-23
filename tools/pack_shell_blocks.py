"""blocks.json entries of the placeholder machine shells from the industry and power shards.

Mirrors `mw_content::shard_blocks`: `block` entries of the `industry-` and `power-` groups listed in
`shard_items/groups.rs`, minus those with a `placement` field (outcrops), plus the `block` entries of the
`logistics-*-later` and `tools-*-later` groups and every `bio-` group (`mw_content::logistics_blocks::later_blocks`, minus the
`PACK_OWNED` keys `trough` and `pen_fence`, which the husbandry pack registers), plus every `block` entry of the
`ENDGAME_GROUPS` and `MAGIC_GROUPS` tables (`mw_content::shard_extra`). Every shell reuses one of
four existing machine texture sets; parts of the large power plants use the role sets of `pack_plant_parts`.
"""
import json
import re
from pathlib import Path

from pack_door_blocks import door_blocks
from pack_furniture_blocks import furniture_blocks
from pack_puzzle_blocks import puzzle_blocks
from pack_camera_blocks import camera_blocks
from pack_command_blocks import command_blocks
from pack_vehicle_blocks import vehicle_blocks
from pack_expedition_blocks import expedition_blocks
from pack_rack import rack_blocks
from pack_utility_blocks import utility_blocks
from pack_factory_shell import factory_entry
from pack_plant_parts import plant_entry, plant_look, plant_twins, window_entry
from pack_plant_plate import plate_brick_entry, plate_entry

ROOT = Path(__file__).resolve().parent.parent
CONTENT = ROOT / "crates" / "mw-content"
# Mirrors `mw_content::shard_items::PACK_OWNED`: the block keys among them (`trough`, `pen_fence`) are skipped here.
PACK_OWNED = {"milk", "egg", "fodder", "trough", "pen_fence", "seed_wheat", "produce_wheat"}


def look_of(group):
    if group.startswith(("logistics-", "tools-", "bio-")):  # later blocks are placeholder cubes (`mw_content::logistics_blocks::later_blocks`)
        return "cooling_rack"
    if group.startswith("industry-structures"):
        return "cooling_rack"
    if group.startswith("industry-"):
        return "assembler"
    if group in ("power-energy-storage", "power-pumped-storage"):
        return "battery"
    return "generator"


def table(source, name):
    """Group names of one `pub const NAME: &[ShardGroup]` table in `groups.rs`."""
    body = re.search(r"pub const " + name + r": &\[ShardGroup\] = &\[(.*?)\n\];", source, re.S).group(1)
    return re.findall(r'group!\("([a-z0-9-]+)"\)', body)


# `DECLARED_BY_MODULE` in `mw_content::shard_extra`: blocks whose handles the magic module declares, skipped.
DRILL_KEYS = ("bulk_drill_t1", "bulk_drill_t2", "bulk_drill_t3",
              "bulk_furnace_t1", "bulk_furnace_t2", "bulk_furnace_t3", "bulk_furnace_casing",
              "mill_stand", "mill_furnace", "mill_cooling", "mill_coiler",
              "works_blast_furnace", "works_skip_hoist", "works_casting_house", "works_dust_catcher", "works_hot_stove",
              "works_converter", "works_ladle_furnace", "works_slab_caster", "works_slab_cutter", "works_coke_oven",
              "plant_terminal_copper", "copper_flash_shaft_t4", "copper_flash_settler_t4", "copper_converter_t4",
              "copper_anode_furnace_t4", "copper_anode_wheel_t4", "copper_cell_t4", "copper_rod_caster_t4",
              "copper_wire_mill_t4", "copper_plate_mill_t4", "copper_foil_drum_t4", "copper_busbar_press_t4",
              "cast_moulder", "cast_cooler", "cast_shaker", "melt_teemer", "vacuum_pumps",
              "grind_feeder", "grind_cyclone", "tool_magazine", "rod_payoff", "rod_spooler", "strip_uncoiler",
              "weld_cooler", "weld_saw", "slurry_tank", "scrap_conveyor", "scrap_sorter")
DECLARED_BY_MODULE = {"essence_pot", "infusion_pedestal_center", "infusion_pedestal_side"}


def extra_blocks():
    """Placeholder cubes of the endgame and magic tables (registration order: endgame, then magic)."""
    source = (CONTENT / "src/shard_items/groups.rs").read_text(encoding="utf-8")
    out = {}
    for name, tex in (("ENDGAME_GROUPS", "cooling_rack"), ("MAGIC_GROUPS", "assembler")):
        for group in table(source, name):
            shard = json.loads((CONTENT / "data/shards" / group / "shard.json").read_text(encoding="utf-8"))
            for e in shard["entries"]:
                if e["kind"] == "block" and e["id"].split(":", 1)[1] not in DECLARED_BY_MODULE:
                    out.setdefault(e["id"].split(":", 1)[1], {"model": "faces", "faces": {
                        "front": tex + "_front", "side": tex + "_side", "up": tex + "_top", "down": tex + "_top"}})
    for key in DRILL_KEYS:  # not in the shards (`mw_content::endgame_recipes::DRILL_KEYS`)
        out[key] = {"model": "faces", "faces": {
            "front": "cooling_rack_front", "side": "cooling_rack_side", "up": "cooling_rack_top", "down": "cooling_rack_top"}}
    return out


# Worldext placeholders borrow an existing terrain look (name stays the block key; art lands later).
WORLDEXT_LOOKS = {
    "mud": "silt", "hardpan": "dirt", "stalagmite": "stone", "stalactite": "stone", "crag_rock": "stone",
    "landmark_boulder": "stone", "landmark_spire": "stone", "landmark_arch": "stone",
    "stone_banded": "sandstone", "cave_crystal": "reef_crystal_rock", "cave_moss": "moss_stone",
    "glow_mushroom": "moss_stone",
}


def worldext_blocks():
    """Placeholder looks of the `WORLDEXT_GROUPS` blocks: terrain pieces reuse a terrain texture, the rest a shell."""
    source = (CONTENT / "src/shard_items/groups.rs").read_text(encoding="utf-8")
    out = {}
    for group in table(source, "WORLDEXT_GROUPS"):
        shard = json.loads((CONTENT / "data/shards" / group / "shard.json").read_text(encoding="utf-8"))
        for e in shard["entries"]:
            if e["kind"] != "block":
                continue
            key = e["id"].split(":", 1)[1]
            tex = WORLDEXT_LOOKS.get(key)
            out.setdefault(key, {"model": "faces", "faces": {"all": tex}} if tex else {"model": "faces", "faces": {
                "front": "cooling_rack_front", "side": "cooling_rack_side", "up": "cooling_rack_top", "down": "cooling_rack_top"}})
    return out


def shell_blocks():
    """Keys (without the base: prefix) in registration order, mapped to their entry."""
    source = (CONTENT / "src/shard_items/groups.rs").read_text(encoding="utf-8")
    groups = table(source, "INDUSTRY_GROUPS")
    out = {}
    for group in groups:
        later_logistics = group.startswith(("logistics-", "tools-")) and "-later" in group
        later_logistics = later_logistics or group == "logistics-drawers"  # drawer cabinets (`logistics_blocks`)
        if not (group.startswith(("industry-", "power-", "bio-")) or later_logistics):
            continue
        shard = json.loads((CONTENT / "data/shards" / group / "shard.json").read_text(encoding="utf-8"))
        tex = look_of(group)
        for e in shard["entries"]:
            placeable = e["kind"] == "block" or e["id"] == "base:drawer_convert"  # an item that is also a cabinet
            if not placeable or "placement" in e.get("fields", {}):
                continue
            key = e["id"].split(":", 1)[1]
            if key in PACK_OWNED:  # registered by the husbandry pack, never a shard block here
                continue
            part = plant_look(key)  # parts of the large plants get a role look of their own
            if key == "shell_window":
                out.setdefault(key, window_entry())
                continue
            if factory_entry(key):
                out.setdefault(key, factory_entry(key))
                continue
            out.setdefault(key, plant_entry(part) if part else {"model": "faces", "faces": {
                "front": tex + "_front", "side": tex + "_side", "up": tex + "_top", "down": tex + "_top"}})
    for key, entry in extra_blocks().items():
        out.setdefault(key, entry)
    for key, entry in worldext_blocks().items():
        out.setdefault(key, entry)
    out.setdefault("plate_casing", plate_entry())  # whole-plate looks, never placed
    out.setdefault("plate_brick", plate_brick_entry())
    for key, entry in plant_twins().items():  # `_ready` / `_lit` twins of the glow parts
        out.setdefault(key, entry)
    out.update(furniture_blocks())  # furniture, trophy stands, catwalks and lamps get real shapes too
    out.update(door_blocks())  # openable blocks get real thin shapes; `_open` variants are appended at the end
    out.update(puzzle_blocks())  # vault circuit wires, source and lamps get real shapes; turns and the lit lamp are appended
    out.update(utility_blocks())  # lift and bounce pads are thin slabs
    out.update(camera_blocks())  # the surveillance probe is a small housing with a lens
    out.update(command_blocks())
    out.update(vehicle_blocks())
    out.update(expedition_blocks())  # consoles, street lamps and the sluice of the fixed expedition map
    out.update(rack_blocks())
    return out
