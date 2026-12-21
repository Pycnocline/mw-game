"""The whole-plate look of formed multi-block casings.

A formed structure draws its casing as merged plates (`mw_world::model`). Casing plates use `Fit::Frame`: a
fixed-width framed panel (bright top-left rim, dark bottom-right rim, faint body gradient) whose border keeps
its width at any plate size. Kiln bricks use `Fit::Tile` with a seamless running-bond brick tile. Rim widths are whole 16-grid units, so they are crisp at
16 pixels and anti-aliased at higher resolutions, as the style guide asks. Output is deterministic.
"""
from pack_canvas import Canvas
from pack_palette import RAMPS

HULL, STEEL = RAMPS["hull"], RAMPS["steel"]


def plate(size):
    """Frame plate: the outline and bright/dark rims are the outer 2 grid units on every side
    (`mw_world::model_frame::EDGE`), the body in between is a plain faint gradient that may stretch."""
    c = Canvas(size)
    c.rect(0, 0, 16, 16, HULL[0])  # outline
    c.gradient(1, 1, 15, 15, STEEL[2], STEEL[1])  # body, faintly darker toward the bottom
    c.rect(1, 1, 15, 2, STEEL[3])  # bright rim: top, left
    c.rect(1, 1, 2, 15, STEEL[3])
    c.rect(1, 14, 15, 15, HULL[2])  # dark rim: bottom, right
    c.rect(14, 1, 15, 15, HULL[2])
    return c


def brick_plate(size):
    """Seamless running-bond bricks for tiled plates: courses of 4 grid units, vertical joints every 8 and
    shifted by 4 on odd courses, so it repeats cleanly at every block edge of a merged plate."""
    soil = RAMPS["soil"]
    c = Canvas(size)
    c.rect(0, 0, 16, 16, soil[0])  # mortar
    for row in range(4):
        y = row * 4
        for k in range(2):
            joint = (k * 8 + (4 if row % 2 else 0)) % 16
            tone = soil[2] if (row + k) % 2 == 0 else soil[1]
            lo, hi = joint + 1, joint + 8  # the brick, one unit of mortar after the joint
            for x0, x1 in ((lo, min(hi, 16)), (0, hi - 16)):  # a brick may wrap past the right edge
                if x1 > x0:
                    c.rect(x0, y + 1, x1, y + 4, tone)
                    c.rect(x0, y + 1, x1, y + 2, soil[3])
    return c


def plate_tiles(size=16):
    return {"plant_plate": plate(size).image(), "plant_plate_brick": brick_plate(size).image()}


def plate_entry():
    """blocks.json entry of `base:plate_casing`: the same tile on every face."""
    return {"model": "faces", "faces": {"all": "plant_plate"}}


def plate_brick_entry():
    """blocks.json entry of `base:plate_brick`."""
    return {"model": "faces", "faces": {"all": "plant_plate_brick"}}
