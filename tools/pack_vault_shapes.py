"""Vault item silhouettes drawn natively at any tile size: one form per shape, tinted
by the item's accent ramp. Same rules as `pack_icon_kit`: top-left light, darkest
tone only on the lower and right edge, no black outline. `seed` varies the small
details (pips, traces) so items of one shape stay told apart."""
import math

from pack_canvas import Canvas
from pack_palette import RAMPS, h

STEEL, PEARL, HULL, VINE, AMBER = (RAMPS[k] for k in ("steel", "pearl", "hull", "vine", "amber"))


def _disc(cx, cy, r, n=24):
    return [(cx + r * math.cos(2 * math.pi * i / n), cy + r * math.sin(2 * math.pi * i / n)) for i in range(n)]


def _box(c, x0, y0, x1, y1, ramp, lit=4):
    """A raised block: lit top and left edge, shaded bottom and right edge."""
    c.rect(x0, y0, x1, y1, ramp[1])
    c.rect(x0 + 0.5, y0 + 0.5, x1 - 0.5, y1 - 0.5, ramp[2])
    c.rect(x0, y0, x1, y0 + 1, ramp[lit])
    c.rect(x0, y0, x0 + 1, y1, ramp[lit - 1])
    c.rect(x0, y1 - 0.8, x1, y1, ramp[0])
    c.rect(x1 - 0.8, y0, x1, y1, ramp[0])


def crystal(size, a, k):
    c = Canvas(size)
    pts = [(8, 1.2), (12.2, 4.6), (11.4, 12.4), (8, 14.8), (4.6, 12.4), (3.8, 4.6)]
    c.poly(pts, a[2])
    c.poly([pts[0], pts[5], pts[4], pts[3]], a[3])
    c.poly([pts[0], pts[1], pts[2], pts[3]], a[1])
    c.poly([(8, 1.2), (6.2, 4.4), (7, 12.4), (8, 14.8)], a[4])
    c.poly([(8, 1.2), (8.8, 4.4), (8, 8), (7, 4.4)], a[3])
    return c.image()


def dust(size, a, k):
    c = Canvas(size)
    c.poly([(2.5, 12.8), (5, 8.6), (8, 5.6), (11, 8.6), (13.5, 12.8)], a[2])
    c.poly([(2.5, 12.8), (5, 8.6), (8, 5.6), (7.4, 9), (5.6, 12.8)], a[3])
    c.poly([(8, 5.6), (11, 8.6), (13.5, 12.8), (10, 12.8), (8.6, 9)], a[1])
    c.rect(2.5, 12.2, 13.5, 13, a[0])
    for x, y in ((6.2, 8.4), (8.4, 7.2), (7.4, 10.4), (9.8, 10)):
        c.rect(x, y, x + 0.9, y + 0.9, a[4])
    return c.image()


def seed(size, a, k):
    c = Canvas(size)
    c.poly(_disc(8, 9, 3.6), a[2])
    c.poly([(8, 3.4), (11.4, 8), (10.8, 12), (8, 13.6), (5.2, 12), (4.6, 8)], a[2])
    c.poly([(8, 3.4), (4.6, 8), (5.2, 12), (8, 13.6), (7, 8)], a[3])
    c.poly([(8, 3.4), (11.4, 8), (10.8, 12), (8, 13.6), (9, 8)], a[1])
    c.line((8, 3.6), (8, 1.4), 0.7, VINE[3])
    c.poly([(8, 2.6), (10.4, 1.6), (9.6, 3.2)], VINE[4])
    return c.image()


def plate(size, a, k):
    c = Canvas(size)
    c.poly([(3, 5), (14, 5), (12.5, 8), (1.5, 8)], a[4])
    c.poly([(1.5, 8), (12.5, 8), (12.5, 10.5), (1.5, 10.5)], a[2])
    c.poly([(12.5, 8), (14, 5), (14, 7.5), (12.5, 10.5)], a[1])
    c.rect(1.5, 8, 12.5, 8.5, a[3])
    return c.image()


def die(size, a, k):
    c = Canvas(size)
    _box(c, 3, 3, 13, 13, STEEL)
    for r in range(3):
        for col in range(3):
            if h(col, r, k) > 0.45:
                c.rect(5 + 2.2 * col, 5 + 2.2 * r, 6.4 + 2.2 * col, 6.4 + 2.2 * r, a[4])
    return c.image()


def board(size, a, k):
    c = Canvas(size)
    _box(c, 2, 3, 14, 13, VINE, 3)
    c.rect(4, 6, 12, 6.6, a[4])
    c.rect(4, 9, 12, 9.6, a[3])
    c.rect(7, 6.6, 7.6, 9, a[3])
    c.poly(_disc(8, 7.8, 0.8), AMBER[4])
    return c.image()


def chip(size, a, k):
    c = Canvas(size)
    for i in (5.4, 7.4, 9.4, 11.4):
        c.rect(i, 2.4, i + 0.8, 4, STEEL[4])
        c.rect(i, 12, i + 0.8, 13.6, STEEL[3])
        c.rect(2.4, i, 4, i + 0.8, STEEL[4])
        c.rect(12, i, 13.6, i + 0.8, STEEL[3])
    _box(c, 4, 4, 12, 12, HULL, 3)
    c.rect(5.8, 5.8, 10.2, 10.2, a[3])
    c.rect(5.8, 5.8, 10.2, 6.5, a[4])
    return c.image()


def core(size, a, k):
    c = Canvas(size)
    c.poly(_disc(8, 8, 6.2), STEEL[1])
    c.poly([(x - 0.3, y - 0.3) for x, y in _disc(8, 8, 5.6)], STEEL[3])
    c.poly(_disc(8, 8, 3.4), HULL[1])
    c.poly(_disc(8, 8, 2.8), a[2])
    c.poly([(x - 0.5, y - 0.5) for x, y in _disc(8, 8, 1.7)], a[4])
    return c.image()


def _slab(c, a):
    _box(c, 3, 2, 13, 14, PEARL, 4)
    return c


def shell(size, a, k):
    c = _slab(Canvas(size), a)
    c.rect(5, 4, 11, 4.8, a[4])
    c.rect(5, 10, 11, 10.8, a[2])
    c.rect(5, 7, 9, 7.6, PEARL[1])
    return c.image()


def card(size, a, k):
    c = _slab(Canvas(size), a)
    c.rect(5, 4, 11, 8, HULL[0])
    c.rect(5.3, 4.3, 10.7, 7.7, a[3])
    c.rect(5.3, 4.3, 10.7, 5, a[4])
    c.rect(5, 10, 11, 10.8, a[2])
    return c.image()


def disk(size, a, k):
    c = Canvas(size)
    _box(c, 3, 2, 13, 14, PEARL, 4)
    c.poly([(10.5, 2), (13, 2), (13, 4.5)], (0, 0, 0, 0))
    c.rect(5, 3, 11, 6, HULL[1])
    c.rect(5.3, 3.3, 10.7, 5.7, a[3])
    c.rect(5, 11, 11, 12, a[4])
    return c.image()


def antenna(size, a, k):
    c = Canvas(size)
    c.poly([(7.2, 6), (8.8, 6), (9.4, 14), (6.6, 14)], STEEL[2])
    c.poly([(7.2, 6), (8, 6), (7.8, 14), (6.6, 14)], STEEL[4])
    c.rect(5.6, 13.2, 10.4, 14.4, STEEL[1])
    for r in (2.2, 3.8, 5.4):
        pts = [(8 + r * math.cos(t), 5.2 - r * math.sin(t)) for t in [math.pi * (0.2 + 0.6 * i / 8) for i in range(9)]]
        for p0, p1 in zip(pts, pts[1:]):
            c.line(p0, p1, 0.8, a[4])
    c.poly(_disc(8, 5.2, 0.9), a[4])
    return c.image()


def orb(size, a, k):
    c = Canvas(size)
    c.poly(_disc(8, 8, 5.4), a[2])
    c.poly([(x - 0.5, y - 0.5) for x, y in _disc(8, 8, 4.4)], a[3])
    c.poly(_disc(9.2, 9.4, 3.0), a[1])
    c.poly([(x - 1.4, y - 1.4) for x, y in _disc(8, 8, 2.6)], a[3])
    c.poly(_disc(5.8, 5.6, 1.2), PEARL[4])
    return c.image()


def tool(size, a, k):
    c = Canvas(size)
    c.line((3, 13.6), (10.4, 6.2), 2.2, STEEL[2])
    c.line((2.6, 13), (10, 5.6), 0.7, STEEL[4])
    c.poly(_disc(11.4, 4.8, 3.2), a[3])
    c.poly([(x - 0.4, y - 0.4) for x, y in _disc(11.4, 4.8, 2.6)], a[4])
    c.poly([(11.4, 4.8), (15, 2.6), (15, 7)], (0, 0, 0, 0))
    c.line((11.4, 4.8), (14.4, 2.8), 0.6, a[1])
    return c.image()


def part(size, a, k):
    c = Canvas(size)
    _box(c, 4, 4, 12, 12, STEEL, 4)
    for x in range(5, 11):
        for y in range(5, 11):
            if (x + y) % 2 == 0:
                c.rect(x + 0.1, y + 0.1, x + 0.9, y + 0.9, a[4])
    return c.image()


SHAPES = {s.__name__: s for s in (crystal, dust, seed, plate, die, board, chip, core, shell, antenna,
                                   orb, card, tool, disk, part)}
