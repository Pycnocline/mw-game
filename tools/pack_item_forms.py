"""Shapes of the item icons that `pack_item_looks` assigns by table: tools, cards and awards
(containers, farm goods and clothes: `pack_item_forms_soft`).

A form is `draw(canvas, ramp)` in 16 x 16 design units, lit from the top left like
`pack_icon_kit`. Handles, paper and glass keep their own color; the ramp is the material."""
import math

from pack_palette import RAMPS

WOOD, STEEL, PAPER, HULL, GLASS = (RAMPS[n] for n in ("wood", "steel", "snow", "hull", "glass"))


def _disc(cx, cy, rx, ry=None, n=28):
    ry = ry or rx
    return [(cx + rx * math.cos(2 * math.pi * i / n), cy + ry * math.sin(2 * math.pi * i / n)) for i in range(n)]


def _ball(c, cx, cy, rx, ry, r):
    c.poly(_disc(cx, cy, rx, ry), r[1])
    c.poly(_disc(cx - rx * 0.1, cy - ry * 0.12, rx * 0.86, ry * 0.84), r[2])
    c.poly(_disc(cx - rx * 0.3, cy - ry * 0.35, rx * 0.42, ry * 0.36), r[3])
    c.rect(cx - rx * 0.5, cy - ry * 0.5, cx - rx * 0.25, cy - ry * 0.25, r[4])


def _slab(c, x0, y0, x1, y1, r):
    """A flat piece with a lit upper left and a shaded lower right edge."""
    c.rect(x0, y0, x1, y1, r[2])
    c.rect(x0, y0, x1, y0 + 1, r[4])
    c.rect(x0, y0, x0 + 1, y1, r[3])
    c.rect(x0, y1 - 1, x1, y1, r[0])
    c.rect(x1 - 1, y0 + 1, x1, y1, r[1])


def _handle(c, end=(11, 5)):
    c.line((3, 13), end, 1.6, WOOD[1])
    c.line((2.7, 12.7), (end[0] - 0.3, end[1] - 0.3), 0.8, WOOD[3])


# tools -------------------------------------------------------------------------------------

def axe(c, r):
    _handle(c, (12, 4))
    c.poly([(7, 3), (11, 2), (13, 5), (10.5, 9), (7, 8.5), (8.5, 6)], r[2])
    c.poly([(7, 3), (11, 2), (10, 4), (8.5, 6)], r[4])
    c.poly([(13, 5), (10.5, 9), (7, 8.5), (10, 7)], r[1])


def shovel(c, r):
    _handle(c, (9, 7))
    c.poly([(8, 6), (11, 2.5), (14, 2), (13.5, 5), (10, 8)], r[2])
    c.poly([(8, 6), (11, 2.5), (14, 2), (10.5, 5.5)], r[4])
    c.poly([(13.5, 5), (10, 8), (9.5, 7), (13, 4)], r[1])


def hoe(c, r):
    _handle(c, (12, 4))
    c.poly([(6, 3), (12.5, 2), (13.5, 4.5), (8, 5), (6.5, 6.5)], r[2])
    c.poly([(6, 3), (12.5, 2), (12, 3), (6.5, 4)], r[4])


def hammer(c, r):
    _handle(c, (10, 6))
    c.poly([(5.5, 4.5), (9, 1.5), (14.5, 7), (11, 10)], r[2])
    c.poly([(5.5, 4.5), (9, 1.5), (10.5, 3), (7, 6)], r[4])
    c.poly([(14.5, 7), (11, 10), (10, 9), (13.5, 6)], r[0])


def sword(c, r):
    c.line((5, 11), (13.5, 2.5), 2.6, r[1])
    c.line((4.7, 10.7), (13.2, 2.2), 1.2, r[4])
    c.line((2, 14), (5, 11), 1.6, WOOD[2])
    c.line((3, 9), (7, 13), 1.4, STEEL[1])


def spear(c, r):
    _handle(c, (11, 5))
    c.poly([(9, 5), (14, 1.5), (11, 7)], r[3])
    c.poly([(14, 1.5), (11, 7), (10, 6)], r[1])


def sickle(c, r):
    _handle(c, (7, 9))
    for i, (a, b) in enumerate(zip([(7, 9), (5, 5.5), (7, 3), (11, 2.5)], [(5, 5.5), (7, 3), (11, 2.5), (14, 5)])):
        c.line(a, b, 1.8 - i * 0.25, r[2])
        c.line((a[0] - 0.3, a[1] - 0.3), (b[0] - 0.3, b[1] - 0.3), 0.7, r[4])


def knife(c, r):
    c.poly([(6.5, 8), (12.5, 2), (14, 2.5), (13, 6), (8.5, 10)], r[2])
    c.poly([(6.5, 8), (12.5, 2), (14, 2.5), (8, 8.6)], r[4])
    c.line((3, 13), (7, 9), 2.4, WOOD[1])
    c.line((2.8, 12.6), (6.6, 8.8), 1, WOOD[3])


def wrench(c, r):
    c.line((4, 12), (11, 5), 2.4, r[1])
    c.line((3.8, 11.6), (10.6, 4.8), 1.2, r[3])
    c.poly(_disc(11.5, 4.5, 3.2), r[2])
    c.poly(_disc(11, 4, 2.2), r[4])
    c.poly([(11, 4.8), (15, 0.8), (15.5, 3), (12.5, 5.6)], (0, 0, 0, 0))


def brush(c, r):
    _handle(c, (9, 7))
    c.line((8.5, 7.5), (10.5, 5.5), 3, STEEL[3])
    c.poly([(9, 5), (13.5, 1.5), (14.5, 2.5), (11, 7)], r[2])
    c.poly([(9, 5), (13.5, 1.5), (11, 5)], r[4])


def drill(c, r):
    c.poly([(2, 8), (6, 4), (10, 8), (6, 12)], HULL[3])
    c.poly([(2, 8), (6, 4), (7.5, 5.5), (3.5, 9.5)], HULL[4])
    c.poly([(8, 6), (10, 8), (14.5, 1.5)], r[2])
    c.line((8.6, 6), (14, 1.8), 0.9, r[4])
    c.line((5, 11), (7, 14), 2, HULL[1])


def wand(c, r):
    c.line((3, 13), (11, 5), 2, r[1])
    c.line((2.7, 12.7), (10.7, 4.7), 0.9, r[3])
    _ball(c, 12, 4, 2.4, 2.4, RAMPS["violet"])


def device(c, r):
    """A hand-held box with a screen."""
    _slab(c, 4, 1, 12, 15, HULL)
    c.rect(5, 3, 11, 9, r[1])
    c.rect(5, 3, 11, 4, r[3])
    c.rect(6, 6, 9, 7, r[4])
    for x in (5, 7.5, 10):
        c.rect(x, 11, x + 1, 12, r[3])


# flat things ----------------------------------------------------------------------------------

def card(c, r):
    _slab(c, 2, 2, 14, 14, HULL)
    c.rect(3, 12, 13, 13, r[2])
    for x in (4, 7, 10):
        c.rect(x, 14, x + 2, 15, RAMPS["gold"][3])


def sheet(c, r):
    c.rect(2, 2, 14, 14, r[1])
    c.rect(2, 2, 14, 3, r[3])
    for v in (5, 8, 11):
        c.rect(3, v, 13, v + 0.5, r[2])
        c.rect(v, 3, v + 0.5, 13, r[2])
    c.poly([(11, 14), (14, 11), (14, 14)], r[4])


def paper(c, r):
    c.rect(3, 1, 13, 15, PAPER[2])
    c.rect(3, 1, 12, 14, PAPER[3])
    c.rect(3, 1, 13, 2, r[2])


def book(c, r):
    c.rect(3, 2, 13, 14, r[2])
    c.rect(3, 2, 5, 14, r[1])
    c.rect(3, 2, 13, 3, r[3])
    c.rect(4, 13, 13, 14, PAPER[3])
    c.rect(4, 14, 13, 15, r[0])


def plaque(c, r):
    """A square kit part: casing pieces, modules, upgrade parts."""
    _slab(c, 1.5, 1.5, 14.5, 14.5, r)
    c.rect(3, 3, 13, 13, HULL[1])
    for x in (2, 13):
        for y in (2, 13):
            c.rect(x, y, x + 1, y + 1, r[4])


def dial(c, r):
    c.poly(_disc(8, 8, 6.8), r[1])
    c.poly(_disc(7.7, 7.7, 6.3), r[3])
    c.poly(_disc(8, 8, 5.2), HULL[1])


def medal(c, r):
    c.poly([(4, 0.5), (7, 0.5), (9.5, 7), (6.5, 7)], RAMPS["crystal"][2])
    c.poly([(12, 0.5), (9, 0.5), (6.5, 7), (9.5, 7)], RAMPS["water"][3])
    _ball(c, 8, 10, 4.8, 4.8, r)
    c.poly(_disc(8, 10, 2.6), r[1])
    c.poly(_disc(7.8, 9.8, 2), r[4])


def trophy(c, r):
    c.poly(_disc(8, 5, 6.4, 3.2), r[1])
    c.poly(_disc(8, 5, 5, 2), (0, 0, 0, 0))
    c.poly([(4, 1.5), (12, 1.5), (11, 7.5), (9, 9), (7, 9), (5, 7.5)], r[2])
    c.poly([(4, 1.5), (7, 1.5), (7, 9), (5, 7.5)], r[4])
    c.rect(7, 9, 9, 12, r[1])
    _slab(c, 4, 12, 12, 15, WOOD)


FORMS = {f.__name__: f for f in (
    axe, shovel, hoe, hammer, sword, spear, sickle, knife, wrench, brush, drill, wand, device, card, sheet, paper, book,
    plaque, dial, medal, trophy)}
