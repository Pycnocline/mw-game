"""JSON manifests, color maps and environment data of the default pack."""
import json
from pathlib import Path

from PIL import Image

from pack_building_blocks import building_blocks
from pack_glass import glass_blocks
from pack_chests import chest_blocks
from pack_decor_blocks import decor_blocks
from pack_groves import grove_blocks
from pack_gui import gui_manifest
from pack_fixture_blocks import fixture_blocks, home_blocks
from pack_fluid_fields import fluid_field_blocks
from pack_fluids import fluid_blocks
from pack_foliage import add_finishes
from pack_petals import add_petals
from pack_charge import charge_blocks
from pack_grass import add_cover
from pack_frontier import frontier_blocks
from pack_campfire import campfire_blocks
from pack_casting import casting_blocks
from pack_props import prop_blocks
from pack_ruins import ruin_blocks
from pack_shell_blocks import shell_blocks
from pack_signal_blocks import signal_blocks
from pack_farm_blocks import farm_models
from pack_small_models import small_models
from pack_conveyor import conveyor_models
from pack_steam import steam_blocks
from pack_steam_parts import steam_templates
from pack_biomes import biome_blocks
from pack_wild_plants import wild_blocks
from pack_world import world_blocks
from vault_blocks_data import DYED_LINES
from pack_parts import (MACHINES, VAULT_LINES, conduit_parts, machine_parts, slab_parts, tag_overlay,
                        templates as part_templates, vault_line_parts)
from pack_tags import tags_json
from pack_solar import later_panels
from pack_tech_blocks import tech_entries
from pack_tubes import RADIUS, TIERS
from pack_vault import vault_blocks
from pack_vault_ae import ae_blocks
from pack_voyage import voyage_blocks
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

SPECIAL_PIPES = {"pipe_extractor": "lamp_green", "pipe_filter": "lamp_grow", "pipe_fork": "lamp_white",
                 "pipe_limiter": "lamp_glow", "pipe_sorter": "lamp_red",
                 "control_cable": "lamp_white"}


# Sensor settings and the mob sensor, which the content tables do not list (see `mw_circuit::Sensor`).
SENSOR_TWINS = {"daylight_sensor_inverted": "daylight_sensor", "mob_sensor": "player_sensor",
                **{f"clock_block_{s}": "clock_block" for s in (2, 5, 10, 30, 60)}}

def dump(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2, ensure_ascii=False, sort_keys=True) + "\n", encoding="utf-8")


def cube(name, **extra):
    return {"model": "faces", "faces": {"all": name}, **extra}


def blocks():
    b = {
        "stone": cube("stone"), "rock": cube("stone"), "basalt": cube("basalt"),
        "rubble": cube("rubble"), "dirt": cube("dirt"), "sand": cube("sand") | {"soaks": "sand"},
        "gravel": cube("gravel"), "snow": cube("snow"), "snow_layer": cube("snow"), "planks": cube("planks"),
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
    for i in (*range(5), 7, 8):
        b[f"ore_root_{i}"] = {**cube(f"ore_root_{i}"), "light": {"level": 3, "color": "#ffb25a"}}
    b.update({"bedrock": cube("bedrock"), "red_sand": cube("red_sand") | {"soaks": "sand"}, "panel": cube("plate")})
    for n in ("red_crystal", "resin_vine", "frost_moss"):
        b["specialty_" + n] = {"model": "cross", "render": "cutout", "texture": "specialty_" + n}
    b["specialty_red_crystal"]["light"] = {"level": 4, "color": "#ff6070"}
    b.update(charge_blocks())
    b.update(decor_blocks())
    b.update(prop_blocks())
    b.update(campfire_blocks())
    b.update(casting_blocks())
    b.update(chest_blocks())
    b.update(home_blocks())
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
    for name, core in SPECIAL_PIPES.items():  # item pipes without a tier: the core's color tells them apart
        plain = {k: v for k, v in b["pipe_t0"].items() if k != "tag_overlay"}
        b[name] = {**plain, "parts": {**plain["parts"], "params": {**plain["parts"]["params"], "core": core}}}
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
    b.update(voyage_blocks())
    b.update(building_blocks())
    b.update(glass_blocks())
    b.update(grove_blocks())
    b.update(fixture_blocks())
    b.update(wild_blocks())
    add_finishes(b)
    add_petals(b)
    add_cover(b)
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
    # Signal sensors and their settings start from the sensor's shell so the tech table can mark them.
    for key, source in SENSOR_TWINS.items():
        b[key] = dict(b[source])
    b.update(tech_entries(b))  # everything still on a borrowed shell gets its own look
    b.update(later_panels(b))
    for key in ["daylight_sensor", "moon_sensor", "player_sensor", "clock_block", *SENSOR_TWINS]:
        b[key].pop("feature", None)  # circuit blocks exist without the factory pack
    # Flowing fluid blocks (`base:<fluid>_flow1` .. `flow7`) look like their source.
    for fluid in ("water", "lava"):
        if fluid in b:
            for level in range(1, 8):
                b[f"{fluid}_flow{level}"] = dict(b[fluid])
    b.update(small_models())  # saplings, carpets, buttons, levers and plates replace their shells
    b.update(farm_models())
    b.update(conveyor_models())
    b.update(signal_blocks())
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


def write_manifests(out, advance, size=TILE, tpls=None, table=None):
    k = size // TILE
    write_layers(out, k, tpls or templates())
    dump(out / "pack.json", {
        "format_version": FORMAT_VERSION, "id": "default", "name": "Default",
        "version": "1.0.0", "tile_size": size, "authors": ["mw-game contributors"],
        "license": "Project asset, produced by tools/gen_default_pack.py",
        "description": "Cool slate shadows, warm amber highlights."})
    dump(out / "blocks.json", {"blocks": table or blocks()})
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
    save(colormap(["#78866a", "#99a35c", "#5e7852", "#6a8c48"]), out / "colormaps" / "grass.png")
    save(colormap(["#66765c", "#84924e", "#4c6648", "#527a3c"]), out / "colormaps" / "foliage.png")
