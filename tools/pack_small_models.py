"""Small blocks that used to show as full machine shells: saplings, carpets, buttons, levers, plates.

The wooden plate, button and lever are signal parts, see `pack_signal_blocks`.
Saplings are crossed planes, the rest are boxes in 1/16 units. Mirrors `mw_mod_blocks::small::SMALL`;
none of them collides. Final art is the art owner's: replace textures, keep the geometry.
"""
from pack_canvas import Canvas

CARPETS = ("white", "black", "red", "orange", "yellow", "green", "blue", "purple")
# Leaf colors (dark, light) of each sapling; the pine grows as a cone.
SAPLINGS = {
    "oak": ((52, 104, 40), (92, 150, 58)), "birch": ((96, 140, 54), (156, 188, 86)),
    "pine": ((30, 78, 56), (56, 116, 78)), "steam": ((38, 110, 100), (88, 170, 150)),
}
TRUNK = (110, 78, 46, 255)


def box(lo, hi, tex):
    return {"from": lo, "to": hi, "faces": {"all": tex}}


def entry(boxes, tex):
    return {"feature": "factory", "model": "faces", "render": "cutout", "faces": {"all": tex},
            "parts": {"boxes": boxes}}


def lever(tip):
    return entry([box([5, 0, 4], [11, 2, 12], "stone"), box([7, 2, 7], [9, 9, 9], "planks"),
                  box([6.5, 9, 6.5], [9.5, 11, 9.5], tip)], "stone")


def hoppers():
    """Base block: a bowl, a throat and a spout toward where it pushes. Not a factory entry."""
    spouts = {"hopper": ([6, 4, 0], [10, 8, 4]), "hopper_east": ([12, 4, 6], [16, 8, 10]),
              "hopper_south": ([6, 4, 12], [10, 8, 16]), "hopper_west": ([0, 4, 6], [4, 8, 10]),
              "hopper_floor": ([6, 0, 6], [10, 4, 10])}
    bowl = [box([0, 10, 0], [16, 16, 16], "iron_block"), box([4, 4, 4], [12, 10, 12], "iron_block")]
    return {key: {"model": "faces", "render": "cutout", "faces": {"all": "iron_block"},
                  "parts": {"boxes": bowl + [box(lo, hi, "iron_block")]}}
            for key, (lo, hi) in spouts.items()}


def small_models():
    """Entries without the base: prefix."""
    out = {f"sapling_{k}": {"model": "cross", "render": "cutout", "texture": f"sapling_{k}"} for k in SAPLINGS}
    for color in CARPETS:
        tex = f"carpet_{color}"
        out[tex] = entry([box([0, 0, 0], [16, 1, 16], tex)], tex)
        out[tex]["soaks"] = "cloth"
        del out[tex]["feature"]  # carpets are part of the survival base
    out["pressure_plate_steel"] = entry([box([1, 0, 1], [15, 1, 15], "plate")], "plate")
    out["wireless_lever"] = lever("glass")
    out.update(hoppers())
    # A shaft carries rotation along whichever straight line it sits on, so it shows
    # a bar on every axis; a gearbox is a banded box.
    out["drive_shaft"] = entry([box([0, 6, 6], [16, 10, 10], "iron_block"), box([6, 0, 6], [10, 16, 10], "iron_block"),
                                box([6, 6, 0], [10, 10, 16], "iron_block")], "iron_block")
    out["gearbox"] = entry([box([2, 2, 2], [14, 14, 14], "planks"), box([0, 5, 5], [16, 11, 11], "iron_block"),
                            box([5, 0, 5], [11, 16, 11], "iron_block"), box([5, 5, 0], [11, 11, 16], "iron_block")], "iron_block")
    # The auto crafter is a base block too: a bench top on a metal body.
    out["crafter"] = {"model": "faces", "faces": {"up": "workbench_top", "down": "iron_block",
                                                  "side": "iron_block"}}
    return out


def sapling_tile(kind, size):
    dark, light = (rgb + (255,) for rgb in SAPLINGS[kind])
    c = Canvas(size)
    c.rect(7, 9, 9, 16, TRUNK)
    if kind == "pine":
        for top, half in ((2, 2), (5, 3), (8, 4)):
            c.rect(8 - half, top + 2, 8 + half, top + 4, dark)
            c.rect(8 - half + 1, top, 8 + half - 1, top + 2, light)
    else:
        c.rect(5, 3, 11, 10, dark)
        c.rect(4, 5, 12, 8, dark)
        for x, y in ((6, 4), (9, 3), (5, 6), (8, 6), (10, 7)):
            c.rect(x, y, x + 2, y + 1, light)
    return c.img.resize((size, size))


def small_tiles(size):
    """Sapling tiles; carpets use the woven tiles of `pack_tech_blocks`."""
    return {f"sapling_{k}": sapling_tile(k, size) for k in SAPLINGS}
