"""The openwork lantern, standing and hanging, and the wooden stool.

The lantern has four thin iron panels with a cut-out pattern around a glowing core, so the
far panels show through the gaps from inside. Boxes are in 1/16 units."""
import math

from PIL import Image

from pack_fixture_blocks import LEG, RAIL, box, corners, entry
from pack_palette import h, pick, ramp

IRON = ramp("#1b1f28", "#272c38", "#353b4a", "#474e5f", "#5b6377")  # cool, or its own warm light turns it to wood
# Sides at 16 px, 8 wide and 9 tall: a border, curls into the corners and a star.
PATTERN = ("########",
           "#..##..#",
           "#.#..#.#",
           "##....##",
           "#..##..#",
           "##....##",
           "#.#..#.#",
           "#..##..#",
           "########")
LEFT, WIDTH, TALL = 4, len(PATTERN[0]), len(PATTERN)
STANDING, HANGING = 2, 4  # height of the lower edge of the cut-out sides


def _solid(x, y, size):
    """Whether the pattern is iron at a point given in 1/16 units from its upper left."""
    if size == 16:
        return PATTERN[int(y)][int(x)] == "#"
    u, v = abs(x / WIDTH * 2 - 1), abs(y / TALL * 2 - 1)
    r = math.hypot(u, v)
    return (max(u, v) > 0.84 or u + v < 0.4 or abs(r - 0.66) < 0.085
            or (abs(u - v) < 0.12 and r > 0.66))


def lattice(size, bottom):
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    unit, top = 16 / size, 16 - bottom - TALL
    for py in range(size):
        for px in range(size):
            x, y = (px + 0.5) * unit - LEFT, (py + 0.5) * unit - top
            if 0 <= x < WIDTH and 0 <= y < TALL and _solid(x, y, size):
                lit = 0.62 - y / TALL * 0.3 + (h(int(x * 2), int(y * 2), 1511) - 0.5) * 0.16
                img.putpixel((px, py), pick(IRON, lit))
    return img


def iron(size):
    """Dark iron: hammered at 16 px, a plain field in finer packs."""
    img, rough = Image.new("RGBA", (size, size)), 0.3 if size == 16 else 0
    for y in range(size):
        for x in range(size):
            img.putpixel((x, y), pick(IRON, 0.5 + (h(x, y, 1517) - 0.5) * rough))
    return img


def lantern_tiles(size):
    return {"lantern_iron": iron(size), "lantern_side": lattice(size, STANDING), "lantern_side_hung": lattice(size, HANGING)}


def lantern(bottom, side, *extra):
    """`bottom` is where the cut-out sides start; the foot hangs two units below."""
    top, metal = bottom + TALL, "lantern_iron"
    skin = {"side": side, "up": metal, "down": metal}
    panels = [box(x0, bottom, z0, x1, top, z1, skin) for x0, z0, x1, z1 in
              ((4, 4, 12, 4.5), (4, 11.5, 12, 12), (4, 4.5, 4.5, 11.5), (11.5, 4.5, 12, 11.5))]
    boxes = [box(4, bottom - 2, 4, 12, bottom - 1, 12, metal), box(5, bottom - 1, 5, 11, bottom, 11, metal),
             {**box(5.5, bottom, 5.5, 10.5, top, 10.5, "lamp_glow"), "glow": True},
             *panels, box(4, top, 4, 12, top + 0.5, 12, metal), box(5, top + 0.5, 5, 11, top + 1, 11, metal), box(7, top + 1, 7, 9, top + 2, 9, metal)]
    return {**entry(metal, *boxes, *corners(4, 12, 4, 12, 1, top + 0.5, top + 1.5, metal), *extra),
            "light": {"color": "#ffc070", "level": 14}}


def stool():
    ties = [box(5, 3, z, 11, 4, z + 1, RAIL) for z in (4, 11)] + [box(x, 3, 5, x + 1, 4, 11, RAIL) for x in (4, 11)]
    return entry("planks", box(3, 7, 3, 13, 9, 13, "planks"), *corners(3.5, 12.5, 3.5, 12.5, 1.5, 0, 7, LEG), *ties)


def lantern_blocks():
    out = {"lantern": lantern(STANDING, "lantern_side"),
           "lantern_hanging": lantern(HANGING, "lantern_side_hung", box(7.5, 15, 7.5, 8.5, 16, 8.5, "lantern_iron")),
           "stool": stool()}
    for block in out.values():
        block.pop("feature")  # part of the base game
    return out
