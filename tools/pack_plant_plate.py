"""The whole-plate look of formed multi-block casings.

A formed plant draws its casing as merged plates: one quad per flat area, with one texture stretched over the
whole plate (`mw_world::model`, `Fit::Stretch`). The plate tile is therefore a seamless panel with no per-block
structure: a bright top-left rim, a dark bottom-right rim, a faint vertical body gradient and one inset panel
line, all in the plant plating colours. Rim and panel widths are whole 16-grid units, so they are crisp at
16 pixels and anti-aliased at higher resolutions, as the style guide asks. Output is deterministic.
"""
from pack_canvas import Canvas
from pack_palette import RAMPS

HULL, STEEL = RAMPS["hull"], RAMPS["steel"]


def plate(size):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, HULL[0])  # outline
    c.gradient(1, 1, 15, 15, STEEL[2], STEEL[1])  # body, faintly darker toward the bottom
    c.rect(1, 1, 15, 2, STEEL[3])  # bright rim: top, left
    c.rect(1, 1, 2, 15, STEEL[3])
    c.rect(1, 14, 15, 15, HULL[2])  # dark rim: bottom, right
    c.rect(14, 1, 15, 15, HULL[2])
    c.rect(4, 4, 12, 5, HULL[2])  # inset panel line, shadow then highlight
    c.rect(4, 5, 12, 6, STEEL[3])
    return c


def brick_plate(size):
    """Warm kiln-brick panel: the same rims and gradient as `plate`, with mortar lines every four grid units."""
    soil = RAMPS["soil"]
    c = Canvas(size)
    c.rect(0, 0, 16, 16, soil[0])
    c.gradient(1, 1, 15, 15, soil[2], soil[1])
    for y in (5, 9, 13):  # mortar courses
        c.rect(1, y, 15, y + 1, soil[0])
    c.rect(1, 1, 15, 2, soil[3])
    c.rect(1, 1, 2, 15, soil[3])
    c.rect(1, 14, 15, 15, soil[0])
    c.rect(14, 1, 15, 15, soil[0])
    return c


def plate_tiles(size=16):
    return {"plant_plate": plate(size).image(), "plant_plate_brick": brick_plate(size).image()}


def plate_entry():
    """blocks.json entry of `base:plate_casing`: the same tile on every face."""
    return {"model": "faces", "faces": {"all": "plant_plate"}}


def plate_brick_entry():
    """blocks.json entry of `base:plate_brick`."""
    return {"model": "faces", "faces": {"all": "plant_plate_brick"}}
