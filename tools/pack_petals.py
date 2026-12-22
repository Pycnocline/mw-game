"""Petal sheets: the tilted petals that give flowers a real blossom near the player.

One sheet is as large as a leaf clump (two tiles wide) and holds 4x4 petals, so every flower shares two layers of the
texture array. A cell is half a tile wide and shows one petal, base at the bottom. The client sets two rings of them
around the stem, see `petals` in the pack format."""
from pack_palette import h, pick
from pack_plants import BLOOMS
from pack_wild_plants import DYED_BLOOMS
from PIL import Image

FLOWERS = {**BLOOMS, **DYED_BLOOMS}  # name: (ramp, center color, seed)
CELLS, SHEETS = 16, ("petals_clump", "petals_more_clump")
SPAN = 8  # design units across a cell


def _half_width(t, kind):
    """Half width of the petal at `t`, 0 at the base and 1 at the tip."""
    if kind == 0:  # round, like a poppy
        return 3.3 * min(1, 0.32 + t * 1.5) * max(0, 1 - max(0, (t - 0.55) / 0.45) ** 2.4) ** 0.5
    if kind == 1:  # pointed, like a lily
        return 3.1 * min(1, 0.34 + t * 1.9) * max(0, 1 - max(0, (t - 0.4) / 0.6) ** 1.5)
    return 3.3 * min(1, 0.3 + t * 1.3) * max(0, 1 - max(0, (t - 0.72) / 0.28) ** 2.6) ** 0.5  # broad, notched tip


def petal(cell, colors, center, seed):
    """One petal at `cell` px: dark throat, light rim, a few veins along its length.

    The lowest row stays clear, or the tip of the petal in the cell below would pick it up as a stray line."""
    img = Image.new("RGBA", (cell, cell), (0, 0, 0, 0))
    kind = seed % 3
    for py in range(cell - 1):
        for px in range(cell):
            x, t = (px + 0.5) * SPAN / cell - SPAN / 2, 1 - (py + 0.5) / (cell - 1)
            half = _half_width(t, kind)
            if abs(x) > half or (kind == 2 and t > 0.86 and abs(x) < 0.8):
                continue
            if t < 0.13:
                img.putpixel((px, py), center)
                continue
            vein = -0.09 if int(abs(x) * 1.4 + 0.3) == 1 else 0
            rim = 0.14 if half - abs(x) < 0.9 or t > 0.86 else 0
            grain = (h(px * 16 // cell, py * 16 // cell, seed) - 0.5) * 0.1
            img.putpixel((px, py), pick(colors, 0.3 + t * 0.42 + rim + vein + grain))
    return img


def petal_tiles(size):
    out = {}
    for i, (name, (colors, center, seed)) in enumerate(FLOWERS.items()):
        sheet = out.setdefault(SHEETS[i // CELLS], Image.new("RGBA", (size * 2, size * 2), (0, 0, 0, 0)))
        cell, slot = size // 2, i % CELLS
        sheet.paste(petal(cell, colors, center, seed), (slot % 4 * cell, slot // 4 * cell))
    return out


def add_petals(blocks):
    for i, (name, (_, _, seed)) in enumerate(FLOWERS.items()):
        blocks[name]["petals"] = {"texture": SHEETS[i // CELLS], "cell": i % CELLS, "height": 11 - seed % 3}
