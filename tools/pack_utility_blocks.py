"""Real shapes of the utility blocks: lift pad, bounce pad and the wet sponge.

Mirrors `mw_mod_blocks::utility`. The pads are thin slabs on the cell floor (the player stands on the
top, so the cell above is free); the desk bell keeps the shape from the furniture table.
Boxes are in 1/16 units, multiples of 0.5.
"""

METAL, GLASS, WOOD = "metal_block", "lamp_white", "planks"


def box(lo, hi, tex):
    return {"from": lo, "to": hi, "faces": {"all": tex}}


def entry(boxes, tex, render="cutout"):
    # The shells are factory placeholders and the `blocks` pack ships with the factory group.
    return {"feature": "factory", "model": "faces", "render": render, "faces": {"all": tex}, "parts": {"boxes": boxes}}


def utility_blocks():
    """Entries without the base: prefix."""
    return {
        "lift_pad": entry([box([1, 0, 1], [15, 3, 15], METAL), box([4, 3, 4], [12, 4, 12], GLASS)], METAL),
        "wet_sponge": {"model": "faces", "faces": {"down": "sponge", "front": "sponge", "side": "sponge", "up": "dirt"}},
        "bounce_pad": entry([box([0, 0, 0], [16, 4, 16], WOOD), box([2, 4, 2], [14, 5, 14], METAL)], WOOD),
    }
