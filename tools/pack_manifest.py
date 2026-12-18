"""JSON manifests, color maps and environment data of the default pack."""
import json
from pathlib import Path

from PIL import Image

from pack_gui import gui_manifest
from pack_tubes import RADIUS, TIERS
from pack_palette import RAMPS, TILE, rgb, save

FORMAT_VERSION = 1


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
    b["torch"] = {"model": "cross", "render": "cutout", "texture": "torch",
                  "light": {"level": 14, "color": "#ffb25a"}}
    b["furnace"] = {"model": "faces", "faces": {
        "front": "furnace_front", "side": "furnace_side", "up": "furnace_side", "down": "furnace_side"}}
    b["workbench"] = {"model": "faces", "faces": {
        "up": "workbench_top", "down": "planks", "side": "workbench_side"}}
    b["chest"] = {"model": "faces", "faces": {
        "front": "chest_front", "side": "chest_side", "up": "chest_top", "down": "chest_top"}}
    b["tank"] = {"model": "faces", "faces": {"side": "tank_side", "up": "tank_top", "down": "tank_top"}}
    for m in ("generator", "press", "assembler", "warehouse"):
        b[m] = {"model": "faces", "faces": {
            "front": m + "_front", "side": m + "_side", "up": m + "_top", "down": m + "_top"}}
    b["generator"]["light"] = {"level": 5, "color": "#ffb25a"}
    for kind in ("cable", "pipe", "fluid_pipe"):
        for tier in range(TIERS):
            b[f"{kind}_t{tier}"] = {"model": "connector", "core": f"{kind}_t{tier}_core",
                                    "arm": f"{kind}_t{tier}_arm", "radius_px": RADIUS[kind]}
        b[kind] = dict(b[f"{kind}_t0"])  # untiered names are aliases of tier 0
    b["wire"] = dict(b["cable_t0"])
    return {"base:" + k: v for k, v in sorted(b.items())}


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


def write_manifests(out, advance):
    dump(out / "pack.json", {
        "format_version": FORMAT_VERSION, "id": "default", "name": "Default",
        "version": "1.0.0", "tile_size": TILE, "authors": ["mw-game contributors"],
        "license": "Project asset, produced by tools/gen_default_pack.py",
        "description": "Cool slate shadows, warm amber highlights."})
    dump(out / "blocks.json", {"blocks": blocks()})
    dump(out / "environment.json", environment())
    dump(out / "gui.json", gui_manifest())
    dump(out / "font" / "default.json", {
        "texture": "default", "cell": [8, 8], "first": 32, "columns": 16, "rows": 6,
        "line_height": 10, "baseline": 7, "advance": advance, "tint": True,
        "coverage": "ascii; other characters fall back to the system font"})
    dump(out / "textures" / "block" / "water.anim.json", {"frames": 4, "frame_ticks": 12})
    save(colormap(["#6f8f7a", "#8fb058", "#4f7a58", "#4f9a3a"]), out / "colormaps" / "grass.png")
    save(colormap(["#5c7a6a", "#7ca04a", "#3f6a4e", "#3d8a30"]), out / "colormaps" / "foliage.png")
