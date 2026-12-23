"""Farm and pasture blocks: four stages of each field crop, the feed trough and the pen fence.

Wheat is crossed planes, one tile a stage. The trough and the fence are boxes in 1/16 units.
"""
from pack_crops import crop_names, crop_tiles
from pack_fixture_blocks import fence
from pack_palette import ramp
from pack_plants import Cutout, blade, ellipse

GREEN = ramp("#2c521c", "#44732a", "#5f9136", "#82b048", "#a9cf66")
TURNING = ramp("#5a641f", "#7d8230", "#a09c40", "#c2b858", "#ded47a")
RIPE = ramp("#8a5a1a", "#b07a26", "#cf9a36", "#e8bc52", "#f8dc84")
STRAWS = ((1.8, -0.8), (4.2, 0.7), (6.6, -0.5), (9.0, 0.6), (11.4, -0.7), (13.9, 0.8))  # x and lean of each straw
# Height of the tips, colors of the straws and ears, and half the length of an ear (0: none yet).
STAGES = ((11.5, GREEN, GREEN, 0.0), (7.5, GREEN, GREEN, 0.0), (4.0, GREEN, TURNING, 1.7), (2.6, TURNING, RIPE, 2.3))


def wheat(size, stage):
    top, straw, ear, half = STAGES[stage]
    c = Cutout(size)
    for i, (x, lean) in enumerate(STRAWS):
        tip = top + (i * 5 % 3) * 0.9
        if half:  # a low leaf beside each straw keeps the field dense
            blade(c, x + 0.8, tip + 5.5, straw, lean * 2.2, 1.5)
        blade(c, x, tip, straw, lean, 1.7 if half else 2.2)
        if half:
            cx, cy = x + lean * 0.8, tip + half
            ellipse(c, cx, cy, 1.0, half, ear[1])
            for k in range(3):  # grains, lit from the left
                ellipse(c, cx - 0.25, cy - half * 0.6 + k * half * 0.6, 0.6, half * 0.28, ear[3 + k % 2])
    return c.image()


WOOD = ramp("#4a2f17", "#6b4522", "#8d5f30", "#ad7c43", "#c99a5c")


def crop_frame(size):
    """Two leaning sticks lashed together near the top, for a crop stick."""
    c = Cutout(size)
    for x, lean in ((4.0, 3.2), (12.0, -3.2), (7.0, 1.0), (9.0, -1.0)):
        blade(c, x, 2.5, WOOD, lean, 1.4)
    ellipse(c, 8.0, 5.0, 2.6, 0.9, WOOD[4])  # the twine
    return c.image()


def farm_tiles(size):
    wheat_tiles = {f"crop_wheat_s{i + 1}": wheat(size, i) for i in range(len(STAGES))}
    return {**wheat_tiles, **crop_tiles(size), "crop_frame": crop_frame(size)}


def trough():
    def box(lo, hi, tex="planks", **faces):
        return {"from": lo, "to": hi, "faces": {"all": tex, **faces}}

    legs = [box([x, 0, z], [x + 2, 4, z + 2], "dark_wood") for x in (1, 13) for z in (3, 11)]
    walls = [box([0, 4, 2], [16, 11, 4]), box([0, 4, 12], [16, 11, 14]),
             box([0, 4, 4], [2, 11, 12]), box([14, 4, 4], [16, 11, 12])]
    feed = box([2, 4, 4], [14, 9, 12], up="hay_bale_top")
    return {"feature": "husbandry", "model": "faces", "render": "cutout", "faces": {"all": "planks"}, "parts": {"boxes": legs + walls + [feed]}}


def farm_models():
    """Entries without the base: prefix."""
    out = {name: {"model": "cross", "render": "cutout", "sway": True, "texture": name}
           for name in [f"crop_wheat_s{i + 1}" for i in range(len(STAGES))] + crop_names()}
    out["crop_stick_double"] = {"model": "cross", "render": "cutout", "texture": "crop_frame"}
    out["trough"] = trough()
    out["pen_fence"] = {**fence("planks", "planks", "dark_wood"), "feature": "husbandry"}
    return out
