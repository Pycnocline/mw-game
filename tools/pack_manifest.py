"""JSON manifests, color maps and environment data of the default pack."""
import json
from pathlib import Path

from PIL import Image

from pack_decor_blocks import decor_blocks
from pack_gui import gui_manifest
from pack_fluid_fields import fluid_field_blocks
from pack_fluids import fluid_blocks
from pack_foliage import add_finishes
from pack_frontier import frontier_blocks
from pack_ruins import ruin_blocks
from pack_shell_blocks import shell_blocks
from pack_steam import steam_blocks
from pack_steam_parts import steam_templates
from pack_biomes import biome_blocks
from pack_world import world_blocks
from vault_blocks_data import DYED_LINES
from pack_parts import (MACHINES, VAULT_LINES, conduit_parts, machine_parts, slab_parts, tag_overlay,
                        templates as part_templates, vault_line_parts)
from pack_tags import tags_json
from pack_tubes import RADIUS, TIERS
from pack_vault import vault_blocks
from pack_vault_ae import ae_blocks
from pack_templates import templates
from pack_palette import RAMPS, TILE, rgb, save, upscale

FORMAT_VERSION = 1

# Independent kiln parts share existing furnace, masonry and power-port materials.
TIER_FAMILIES = {"press": "press", "crusher": "crusher", "lathe": "lathe_t1", "wire_drawer": "wire_drawer_t1",
                 "former": "former_t1", "assembler": "assembler", "generator": "generator",
                 "electrolyzer": "electrolyzer_t1", "water_pump": "water_pump_t1", "cooler": "cooler_t2"}
KILN_PARTS = {"kiln_ctrl": "smelting_furnace_t1", "kiln_brick": "ruin_brick",
              "kiln_port": "vault_tunnel_power"}

ICON_SOURCES = {name: "item/" + source for name, source in KILN_PARTS.items()}


def dump(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2, ensure_ascii=False, sort_keys=True) + "\n", encoding="utf-8")


def cube(name, **extra):
    return {"model": "faces", "faces": {"all": name}, **extra}


def blocks():
    b = {
        "stone": cube("stone"), "rock": cube("stone"), "basalt": cube("basalt"),
        "rubble": cube("rubble"), "dirt": cube("dirt"), "sand": cube("sand"),
        "gravel": cube("gravel"), "snow": cube("snow"), "planks": cube("planks"),
        "copper_block": cube("copper_block"), "iron_block": cube("iron_block"), "coal_block": cube("coal_block"),
        "cobble": cube("rubble"),
        "plate": cube("plate"),
        "grass": {"model": "faces", "faces": {
            "up": {"texture": "grass_top", "tint": "grass"}, "down": "dirt",
            "side": {"texture": "dirt", "overlay": "grass_side_overlay", "overlay_tint": "grass"}}},
        "log": {"model": "faces", "faces": {"up": "log_top", "down": "log_top", "side": "log_side"}},
        "leaves": {"model": "faces", "render": "cutout",
                   "faces": {"all": {"texture": "leaves", "tint": "foliage"}}},
        "water": {"model": "faces", "render": "translucent", "animation": "water",
                  "faces": {"all": "water"}},
    }
    for ore in ("coal", "copper", "tin", "iron", "lead", "gold", "zinc", "nickel", "sulfur", "quartz"):
        b["ore_" + ore] = cube("ore_" + ore)
    for i in range(5):
        b[f"ore_root_{i}"] = {**cube(f"ore_root_{i}"), "light": {"level": 3, "color": "#ffb25a"}}
    b.update({"bedrock": cube("bedrock"), "red_sand": cube("red_sand"), "panel": cube("plate"),
              "glass": {"model": "faces", "render": "cutout", "faces": {"all": "glass"}}})
    for n in ("red_crystal", "resin_vine", "frost_moss"):
        b["specialty_" + n] = {"model": "cross", "render": "cutout", "texture": "specialty_" + n}
    b["specialty_red_crystal"]["light"] = {"level": 4, "color": "#ff6070"}
    b.update(decor_blocks())
    # The torch is a five-variant family: north, east, south, west wall and floor.
    # Wall variants are authored on the north wall and turned; the post leans out of the wall.
    for turns, label in enumerate(("north", "east", "south", "west", "floor")):
        post = {"from": [6, 0, 6], "to": [10, 13, 10], "faces": {"all": "torch"}}
        if label != "floor":
            post["tilt"] = {"dir": "south", "deg": 25, "pivot": [8, 0, 8], "shift": [0, 3, -5.5]}
        parts = {"boxes": [post]}
        if 0 < turns < 4:
            parts["rotate_y"] = turns
        b["torch_" + label] = {"model": "faces", "render": "cutout", "faces": {"all": "torch"},
                               "light": {"level": 14, "color": "#ffb25a"}, "parts": parts}
    for half in ("lower", "upper"):
        for state, hi in (("closed", [16, 16, 3]), ("open", [3, 16, 16])):
            b[f"wooden_door_{half}_{state}"] = {
                "model": "faces", "render": "cutout", "faces": {"all": "planks"},
                "parts": {"boxes": [{"from": [0, 0, 0], "to": hi, "faces": {"all": "planks"}}]},
            }
    b["bed"] = {
        "model": "faces", "render": "cutout", "faces": {"all": "planks"},
        "parts": {"boxes": [{"from": [0, 0, 0], "to": [16, 9, 16], "faces": {"all": "planks"}}]},
    }
    b["furnace"] = {"model": "faces", "faces": {
        "front": "furnace_front", "side": "furnace_side", "up": "furnace_side", "down": "furnace_side"}}
    b["workbench"] = {"model": "faces", "faces": {
        "up": "workbench_top", "down": "planks", "side": "workbench_side"}}
    b["chest"] = {"model": "faces", "faces": {
        "front": "chest_front", "side": "chest_side", "up": "chest_top", "down": "chest_top"}}
    # Bigger chests share the plain chest's look until the pack gives them their own.
    for big in ("chest_copper", "chest_iron"):
        b[big] = dict(b["chest"])
    b["tank"] = {"model": "faces", "faces": {"side": "tank_side", "up": "tank_top", "down": "tank_top"}}
    for m in MACHINES:
        b[m] = {"model": "faces", "faces": {
            "front": m + "_front", "side": m + "_side", "up": m + "_top", "down": m + "_top"}}
    # Glow while working: amber is power, cyan is processing, violet is storage.
    for m, (level, color) in {
        "generator": (5, "#ffb25a"), "press": (4, "#5ad8e8"), "assembler": (4, "#5ad8e8"),
        "crusher": (4, "#5ad8e8"), "lathe_t1": (4, "#5ad8e8"), "wire_drawer_t1": (4, "#5ad8e8"),
        "former_t1": (4, "#5ad8e8"),
        "water_pump_t1": (3, "#5ad8c8"),
        "electrolyzer_t1": (4, "#5ad8e8"),
        "still_t1": (4, "#ffb25a"),
        "fractionator_t2": (4, "#ffb25a"),
        "fractionator_t3": (4, "#ffb25a"),
        "cooling_rack": (2, "#5ad8e8"),
        "cooler_t2": (3, "#82d2d4"),
        "smelting_furnace_t1": (7, "#ff9a4a"),
        "warehouse": (3, "#a68cf4"), "battery": (2, "#ffb25a"),
        "furnace": (8, "#ff9a4a"),
    }.items():
        b[m]["light"] = {"level": level, "color": color}
    for kind in ("cable", "pipe", "fluid_pipe"):
        for tier in range(TIERS):
            b[f"{kind}_t{tier}"] = {"feature": "factory", "model": "connector", "core": f"{kind}_t{tier}_core",
                                    "arm": f"{kind}_t{tier}_arm", "radius_px": RADIUS[kind],
                                    "parts": conduit_parts(kind, tier), "tag_overlay": tag_overlay(kind)}
        b[kind] = dict(b[f"{kind}_t0"])  # untiered names are aliases of tier 0
    b["wire"] = dict(b["cable_t0"])
    # Logistics shard blocks reuse the look of the part they extend (mirrors `mw_content::logistics_blocks`).
    for tier in range(TIERS):
        for variant in ("pipe_sealed", "pipe_wide", "pipe_wide_sealed"):
            b[f"{variant}_t{tier}"] = dict(b[f"pipe_t{tier}"])
    b["freq_chest"] = dict(b["chest"])
    for tier in (1, 2, 3):
        b[f"chest_t{tier}"] = dict(b["chest_copper"])
    for tier in (1, 2):
        b[f"tank_t{tier}"] = dict(b["tank"])
    for tier in range(8):
        b[f"mass_tank_t{tier}"] = dict(b["tank"])
    b.update(vault_blocks())
    ae_blocks(b)
    b.update(fluid_field_blocks())
    b.update(world_blocks())
    b.update(biome_blocks())
    b.update(ruin_blocks())
    b.update(fluid_blocks())
    b.update(frontier_blocks())
    add_finishes(b)
    # storage lines share the conduit geometry; 2D faces remain the fallback
    for key in [*VAULT_LINES, *("vault_" + k for k, _ in DYED_LINES)]:
        b[key]["feature"] = "vault"
        b[key]["parts"] = vault_line_parts(key)
    b["solar_panel_t1"] = {"feature": "factory", "model": "faces", "faces": {
        "up": "solar_panel_t1_top", "down": "solar_panel_t1_side", "side": "solar_panel_t1_side"},
        "parts": slab_parts("solar_panel_t1_top", "solar_panel_t1_side")}
    for m in MACHINES:  # the 2D faces stay as the fallback; `parts` adds real geometry
        b[m]["feature"] = "factory"
        b[m]["parts"] = machine_parts(m)
    for part, source in KILN_PARTS.items():
        b[part] = dict(b[source])
    for state, level in (("ready", 3), ("lit", 10)):  # glow twins of the kiln controller: same faces, dimmer or brighter light
        b[f"kiln_ctrl_{state}"] = {**b["kiln_ctrl"], "light": {**b["kiln_ctrl"]["light"], "level": level}}
    for key, entry in shell_blocks().items():  # placeholder machine shells never replace a real look
        if key not in b:
            family = TIER_FAMILIES.get(key.rsplit("_t", 1)[0])
            # Higher tiers of a machine with its own art keep that face instead of the generic shell.
            b[key] = {"model": "faces", "faces": dict(b[family]["faces"])} if family else entry
    b.update(steam_blocks())  # steam-age tier 0/1 machines take the brass look over the shells
    # Flowing fluid blocks (`base:<fluid>_flow1` .. `flow7`) look like their source.
    for fluid in ("water", "lava"):
        if fluid in b:
            for level in range(1, 8):
                b[f"{fluid}_flow{level}"] = dict(b[fluid])
    return {"base:" + k: v for k, v in sorted(b.items())}


def merged_part_templates():
    tpls = part_templates()
    tpls["templates"].update(steam_templates())
    return tpls


def environment():
    return {
        "sky": {"day": "#8fb8e8", "dusk": "#e8935a", "night": "#10142a"},
        "sun_color": "#ffe2b0", "moon_color": "#9db4e8",
        "ambient": {"day": "#8a95b8", "night": "#262c4a"},
        "fog": {"color": "#a9bde0", "start": 0.6, "end": 1.0},
        "block_light_color": "#ffb25a",
        "shadow_tint": "#2a3560", "ambient_occlusion": 0.55,
        "tone": {"contrast": 1.08, "saturation": 1.05},
    }


def colormap(stops):
    """32x32 map: x is cold to hot, y is dry to wet; top-left is the cold, dry corner."""
    img = Image.new("RGBA", (32, 32))
    c = [rgb(s) for s in stops]
    for y in range(32):
        for x in range(32):
            t, w = x / 31, y / 31
            p = [c[0][k] + (c[1][k] - c[0][k]) * t for k in range(3)]
            q = [c[2][k] + (c[3][k] - c[2][k]) * t for k in range(3)]
            img.putpixel((x, y), tuple(int(p[k] + (q[k] - p[k]) * w) for k in range(3)) + (255,))
    return img


METALS = {
    "iron": "#8c7468", "copper": "#b8683c", "tin": "#8e9aa8", "lead": "#555a82", "gold": "#e0ae34",
    "zinc": "#7b97b5", "nickel": "#74917a", "silver": "#b4c0d0", "steel": "#5d667e", "bronze": "#a87838",
}
FAMILIES = {
    "ingot": {"kind": "item", "name": "ingot_{material}", "group": "metal", "layers": [{"template": "ingot"}]},
    "plate": {"kind": "item", "name": "plate_{material}", "group": "metal", "layers": [{"template": "plate"}]},
    "dust": {"kind": "item", "name": "dust_{material}", "group": "metal", "layers": [{"template": "dust"}]},
    "gear": {"kind": "item", "name": "gear_{material}", "group": "metal", "layers": [{"template": "gear"}]},
    "rod": {"kind": "item", "name": "rod_{material}", "group": "metal", "layers": [{"template": "rod"}]},
    "tube": {"kind": "item", "name": "tube_{material}", "group": "metal", "layers": [{"template": "tube"}]},
    "nugget": {"kind": "item", "name": "nugget_{material}", "group": "metal", "layers": [{"template": "nugget"}]},
    "ore": {"kind": "block", "name": "ore_overlay_{material}", "group": "ore",
            "layers": [{"texture": "block/stone"}, {"template": "ore_overlay"}]},
}


def write_layers(out, k, tpls):
    dump(out / "materials.json", {
        "materials": {k: {"color": v} for k, v in sorted(METALS.items())},
        "groups": {"metal": sorted(METALS), "ore": ["iron", "copper", "tin", "lead", "gold", "zinc", "nickel", "silver"]}})
    dump(out / "compose.json", {"version": 1, "families": FAMILIES})
    for name, img in tpls.items():
        save(upscale(img, k), out / "templates" / (name + ".png"))


def write_manifests(out, advance, size=TILE, tpls=None):
    k = size // TILE
    write_layers(out, k, tpls or templates())
    dump(out / "pack.json", {
        "format_version": FORMAT_VERSION, "id": "default", "name": "Default",
        "version": "1.0.0", "tile_size": size, "authors": ["mw-game contributors"],
        "license": "Project asset, produced by tools/gen_default_pack.py",
        "description": "Cool slate shadows, warm amber highlights."})
    dump(out / "blocks.json", {"blocks": blocks()})
    dump(out / "models" / "templates.json", merged_part_templates())
    dump(out / "models" / "tags.json", tags_json())
    dump(out / "environment.json", environment())
    dump(out / "gui.json", gui_manifest(k))
    dump(out / "font" / "default.json", {
        "texture": "default", "cell": [8 * k, 8 * k], "first": 32, "columns": 16, "rows": 6,
        "line_height": 10 * k, "baseline": 7 * k, "advance": [a * k for a in advance], "tint": True,
        "coverage": "ascii; other characters fall back to the system font"})
    dump(out / "textures" / "block" / "water.anim.json", {"frames": 4, "frame_ticks": 12})
    dump(out / "textures" / "block" / "lava.anim.json", {"frames": 4, "frame_ticks": 20})
    save(colormap(["#6f8f7a", "#8fb058", "#4f7a58", "#4f9a3a"]), out / "colormaps" / "grass.png")
    save(colormap(["#5c7a6a", "#7ca04a", "#3f6a4e", "#3d8a30"]), out / "colormaps" / "foliage.png")
