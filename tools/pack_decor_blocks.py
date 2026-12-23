"""Block entries for the surface decoration textures drawn in pack_decor."""

# Cross plants. `sway` hints that the renderer may animate them in wind.
PLANTS = {
    "tall_grass": True, "grass_tuft": True, "bloom_gold": False, "flower_blue": False, "bloom_white": False,
    "flower_violet": False, "fern": True, "shroom_brown": False, "shroom_red": False, "shroom_pale": False,
    "needle_shrub": False, "pine_sprout": False, "snow_tuft": True, "ice_bloom": False, "reed": True,
    "cattail": True, "bog_flower": False, "glow_fern": True, "spore_bulb": False, "dry_bush": False,
    "thorn_shrub": False, "dry_tuft": True, "cactus_flower": False,
    "lavender": True, "flower_red": False, "bloom_pink": True, "leaf_vine": True,
    "sea_grass": True,
}
LIGHTS = {"glow_fern": (5, "#66ffcc"), "spore_bulb": (3, "#a6ff6a")}


def decor_blocks():
    b = {}
    for name, sway in PLANTS.items():
        b[name] = {"model": "cross", "render": "cutout", "texture": name}
        if sway:
            b[name]["sway"] = True
        if name in LIGHTS:
            b[name]["light"] = {"level": LIGHTS[name][0], "color": LIGHTS[name][1]}
    b["cactus"] = {"model": "faces", "faces": {"side": "cactus_side", "up": "cactus_top", "down": "cactus_top"}}
    for name in ("limestone", "sandstone", "permafrost", "silt", "moss_stone"):  # sedimentary strata cubes
        b[name] = {"model": "faces", "faces": {"all": name}}
    b["clay"] = {"model": "faces", "faces": {"all": "clay"}}
    b["deep_stone"] = {"model": "faces", "faces": {"all": "deep_stone"}}
    for name, tint, cloudy in (("ice", "#b6dff5", 0.2), ("pack_ice", "#cfe6f3", 0.85), ("blue_ice", "#5aa2ee", 0.4)):
        b[name] = {"model": "faces", "render": "translucent", "faces": {"all": name},
                   "inside": {"tint": tint, "cloudy": cloudy}}
    return b
