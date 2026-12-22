"""Item icons drawn natively at any tile size, from shared forms and material ramps.

Each form is one drawing in 16 x 16 design units, lit from the top left: the
brightest tone on top and left faces, the darkest only on the lower and right
edge, no black outline. A material changes only the ramp, so a family (ingots,
buckets, pickaxes) shares one silhouette. Rules: docs/design/art/item-icons.md."""
import math

from pack_canvas import Canvas
from pack_palette import RAMPS, rgb

CLEAR = (0, 0, 0, 0)


def _r(ramp):
    """A ramp by name, or a five-tone list as derived from an item color."""
    return RAMPS[ramp] if isinstance(ramp, str) else ramp


def _ring(cx, cy, r, n=24, flat=1.0):
    return [(cx + r * math.cos(2 * math.pi * i / n), cy + r * flat * math.sin(2 * math.pi * i / n)) for i in range(n)]


def _erase(c, pts):
    c.poly(pts, CLEAR)


def ingot(size, metal):
    r, c = _r(metal), Canvas(size)
    c.poly([(4, 4.5), (14, 4.5), (11.5, 7.5), (2, 7.5)], r[4])          # top face
    c.poly([(2, 7.5), (11.5, 7.5), (11.5, 12.5), (2, 12.5)], r[2])      # front face
    c.poly([(11.5, 7.5), (14, 4.5), (14, 9.5), (11.5, 12.5)], r[1])     # right face
    c.poly([(5, 5.5), (12.5, 5.5), (10.8, 7), (3.8, 7)], r[3])          # stamped recess
    c.rect(2, 7.5, 11.5, 8.5, r[3])                                      # front highlight
    c.rect(2, 11.5, 11.5, 12.5, r[1])
    c.rect(11.5, 12, 12.5, 12.5, r[0])
    return c.image()


def plate(size, metal):
    r, c = _r(metal), Canvas(size)
    c.poly([(3, 5), (14, 5), (12.5, 8), (1.5, 8)], r[4])
    c.poly([(1.5, 8), (12.5, 8), (12.5, 10.5), (1.5, 10.5)], r[2])
    c.poly([(12.5, 8), (14, 5), (14, 7.5), (12.5, 10.5)], r[1])
    c.rect(1.5, 8, 12.5, 8.5, r[3])
    return c.image()


def rod(size, metal):
    """A round bar lying on the diagonal, lit from the top left."""
    r, c = _r(metal), Canvas(size)
    c.line((2.5, 13.5), (13.5, 2.5), 2.4, r[1])
    c.line((2.5, 13.2), (13.2, 2.5), 1.8, r[2])
    c.line((2.5, 12.9), (12.9, 2.5), 0.9, r[3])
    c.line((3.4, 12.2), (11.6, 4.0), 0.4, r[4])
    return c.image()


def tube(size, metal):
    """A short pipe seen from an angle: open mouth at the upper left, bore showing."""
    r, c = _r(metal), Canvas(size)
    c.line((4, 12), (12.5, 3.5), 4.2, r[1])
    c.line((4, 11.6), (12.1, 3.5), 3.4, r[2])
    c.line((4, 11.2), (11.7, 3.5), 1.6, r[3])
    c.poly(_ring(4.2, 11.8, 2.2, 18, 1.0), r[0])
    c.poly(_ring(4.0, 11.6, 1.5, 18, 1.0), r[4])
    c.poly(_ring(3.8, 11.4, 0.9, 14, 1.0), r[0])
    return c.image()


def bucket(size, liquid=None):
    """Steel pail; `liquid` is (dark, mid, light) hex colors, or None for empty."""
    s, c = RAMPS["steel"], Canvas(size)
    for p0, p1 in (((3, 5), (4.5, 2.2)), ((4.5, 2.2), (8, 1.4)), ((8, 1.4), (11.5, 2.2)), ((11.5, 2.2), (13, 5))):
        c.line(p0, p1, 0.9, s[3])                                        # bail handle
    c.poly([(3, 5.5), (13, 5.5), (11.5, 13.5), (4.5, 13.5)], s[2])       # tapered body
    c.poly([(3, 5.5), (5.2, 5.5), (5.8, 13.5), (4.5, 13.5)], s[3])       # lit left side
    c.poly([(11, 5.5), (13, 5.5), (11.5, 13.5), (10.4, 13.5)], s[1])     # shaded right side
    c.rect(4.5, 13, 11.5, 14, s[0])
    c.rect(2.5, 4.5, 13.5, 5.8, s[4])                                    # rim
    c.rect(2.5, 5.5, 13.5, 6, s[2])
    inside = [(3.5, 6), (12.5, 6), (12.2, 7.5), (3.8, 7.5)]
    if liquid is None:
        c.poly(inside, s[0])
        c.rect(4, 7, 12, 7.5, s[1])
    else:
        dark, mid, light = (rgb(x) for x in liquid)
        c.poly(inside, dark)
        c.rect(3.8, 6, 12.2, 6.8, light)
        c.rect(3.8, 6.8, 12.2, 7.5, mid)
    return c.image()


def pick(size, head):
    h, w, c = _r(head), RAMPS["wood"], Canvas(size)
    c.line((3, 13.5), (11, 5.5), 1.4, w[2])
    c.line((2.6, 13), (10.6, 5), 0.5, w[4])
    c.line((3.5, 14), (11.5, 6), 0.4, w[0])
    c.poly([(4.5, 5), (8, 2.5), (12.5, 2.5), (14.5, 5.5), (14.5, 8.5), (13, 6.5), (11.5, 4.8), (8.5, 4.5), (6, 6)], h[3])
    c.poly([(4.5, 5), (8, 2.5), (12.5, 2.5), (12, 3.4), (8.4, 3.6), (5.8, 5.4)], h[4])
    c.poly([(14.5, 5.5), (14.5, 8.5), (13, 6.5), (13.6, 5.4)], h[1])
    return c.image()


def _haft(c):
    w = RAMPS["wood"]
    c.line((3, 13.5), (11, 5.5), 1.4, w[2])
    c.line((2.6, 13), (10.6, 5), 0.5, w[4])
    c.line((3.5, 14), (11.5, 6), 0.4, w[0])


def axe(size, head):
    h, c = _r(head), Canvas(size)
    _haft(c)
    c.poly([(7, 4), (10, 1.5), (12, 3), (13.5, 5), (11, 7.5), (10.5, 5.5), (9, 5)], h[3])
    c.poly([(7, 4), (10, 1.5), (12, 3), (9.6, 3.4)], h[4])
    c.poly([(13.5, 5), (11, 7.5), (10.8, 6), (12.4, 4.6)], h[1])
    return c.image()


def shovel(size, head):
    h, c = _r(head), Canvas(size)
    _haft(c)
    c.poly([(9, 4.5), (11.5, 2), (14, 2), (14, 4.5), (11.5, 7)], h[3])
    c.poly([(9, 4.5), (11.5, 2), (14, 2), (11.8, 3.2)], h[4])
    c.poly([(14, 2), (14, 4.5), (11.5, 7), (12, 5)], h[1])
    return c.image()


def shears(size):
    h, k, c = _r("iron"), RAMPS["bark"], Canvas(size)
    c.line((5, 10), (13, 2), 0.9, h[3])
    c.line((3, 3), (11, 11), 0.9, h[2])
    c.rect(2, 10, 5.5, 13.5, k[2])
    c.rect(10.5, 10.5, 14, 14, k[2])
    return c.image()


def boat(size):
    w, c = RAMPS["wood"], Canvas(size)
    c.poly([(1.5, 7), (14.5, 7), (12, 12.5), (4, 12.5)], w[2])
    c.poly([(1.5, 7), (14.5, 7), (13.8, 8.4), (2.2, 8.4)], w[4])
    c.poly([(3, 10.5), (13, 10.5), (12, 12.5), (4, 12.5)], w[1])
    c.line((3, 9.5), (13, 9.5), 0.4, w[0])
    c.line((5, 4), (11, 10), 0.9, w[3])
    c.poly([(3.5, 2), (6, 3.5), (5, 5), (3, 3.5)], w[4])
    return c.image()


def dust(size, metal):
    """A small heap with a few bright grains on the lit slope."""
    r, c = _r(metal), Canvas(size)
    c.poly([(2.5, 12.5), (5, 8.5), (8, 6), (11, 8.5), (13.5, 12.5)], r[2])
    c.poly([(2.5, 12.5), (5, 8.5), (8, 6), (7.5, 9), (5.5, 12.5)], r[3])
    c.poly([(8, 6), (11, 8.5), (13.5, 12.5), (10, 12.5), (8.5, 9)], r[1])
    c.rect(2.5, 12, 13.5, 12.8, r[0])
    for x, y in ((6, 8.5), (8, 7.5), (7, 10.5), (9.5, 10)):
        c.rect(x, y, x + 0.9, y + 0.9, r[4])
    return c.image()


def stick(size):
    w, c = RAMPS["wood"], Canvas(size)
    c.line((3, 13), (13, 3), 1.6, w[2])
    c.line((2.6, 12.6), (12.6, 2.6), 0.6, w[4])
    c.line((3.5, 13.5), (13.5, 3.5), 0.5, w[0])
    return c.image()


def gear(size, metal="steel"):
    r, c = _r(metal), Canvas(size)
    teeth = []
    for i in range(8):
        a = 2 * math.pi * i / 8
        for da, rad in ((-0.26, 5.2), (-0.17, 7), (0.17, 7), (0.26, 5.2)):
            teeth.append((8 + rad * math.cos(a + da), 8 + rad * math.sin(a + da)))
    c.poly(teeth, r[1])
    c.poly([(x - 0.4, y - 0.4) for x, y in teeth], r[3])
    c.poly(_ring(8, 8, 4.6), r[2])
    c.poly(_ring(7.6, 7.6, 4.0), r[3])
    c.poly(_ring(8, 8, 2.2), r[0])
    c.poly(_ring(8.2, 8.2, 1.7), r[1])
    _erase(c, _ring(8, 8, 1.4, 12))
    return c.image()


def _arc(cx, cy, r, a0, a1, n=8):
    return [(cx + r * math.cos(a0 + (a1 - a0) * i / n), cy + r * math.sin(a0 + (a1 - a0) * i / n)) for i in range(n + 1)]


def wire(size):
    """A copper coil seen from the front: a lit arc upper left, a shaded arc lower right."""
    r, c = RAMPS["copper"], Canvas(size)
    c.poly(_ring(8, 8, 6.3), r[2])
    for pts, col in ((_arc(8, 8, 4.8, math.pi * 0.75, math.pi * 1.6), r[4]), (_arc(8, 8, 5.6, math.pi * 1.55, math.pi * 1.95), r[3]),
                     (_arc(8, 8, 5.4, -0.1, math.pi * 0.7), r[1])):
        for p0, p1 in zip(pts, pts[1:]):
            c.line(p0, p1, 1.4, col)
    if c.hd:
        for i in range(0, 24, 3):  # winding: short slanted ticks across the band
            a = 2 * math.pi * i / 24
            c.line((8 + 3.2 * math.cos(a), 8 + 3.2 * math.sin(a)), (8 + 5.8 * math.cos(a + 0.25), 8 + 5.8 * math.sin(a + 0.25)), 0.35, r[0])
    c.poly(_ring(8, 8, 2.9), r[0])
    _erase(c, _ring(8, 8, 2.3, 16))
    return c.image()


def circuit(size):
    """继电器：木底座上一卷铜线圈，右边是衔铁和触点。"""
    b, w, r, k = RAMPS["bark"], RAMPS["amber"], _r("iron"), RAMPS["coal"]
    c = Canvas(size)
    c.rect(2, 11, 14, 14, b[0])
    c.rect(2.5, 11, 13.5, 13.5, b[2])
    c.rect(2.5, 11, 13.5, 11.5, b[3])
    c.rect(3, 4, 9, 11, k[0])
    for i in range(6):  # 一圈圈铜线
        y = 4.5 + i
        c.rect(3.5, y, 8.5, y + 0.5, w[4])
        c.rect(3.5, y + 0.5, 8.5, y + 1, w[1])
    c.rect(5, 2.5, 7, 4, r[2])
    c.rect(5, 2.5, 13, 3.5, r[3])
    c.rect(11.5, 3, 13, 11, r[1])
    c.rect(11.5, 3, 12, 11, r[3])
    c.rect(10, 6.5, 11.5, 7.5, w[3])
    return c.image()


def linkage(size):
    """联动件：两根铁连杆在顶上的铜销轴处铰接，像一只弯起的胳膊。"""
    r, w = _r("iron"), RAMPS["amber"]
    c = Canvas(size)
    for end, tone in (((13, 11), 2), ((3.5, 12), 3)):
        c.line((7, 4.5), end, 3.6, r[0])
        c.line((7, 4.5), end, 2.6, r[tone])
        c.poly(_ring(*end, 2.2), r[0])
        c.poly(_ring(*end, 1.7), r[tone + 1])
        c.poly(_ring(*end, 0.7), r[0])
    c.poly(_ring(7, 4.5, 2.7), r[0])
    c.poly(_ring(7, 4.5, 2.1), w[2])
    c.poly(_ring(7, 4.5, 1), w[4])
    return c.image()


def lump(size, base, flecks=(), seed=0):
    """A faceted rock: a lit upper left facet, a mid body and a shaded lower right."""
    r, c = _r(base), Canvas(size)
    body = [(3.5, 9), (4.5, 5.5), (8, 3.5), (12, 5), (13.5, 9), (11.5, 12.5), (6, 12.5)]
    c.poly(body, r[2])
    c.poly([(3.5, 9), (4.5, 5.5), (8, 3.5), (9, 6), (6.5, 8.5)], r[4])
    c.poly([(8, 3.5), (12, 5), (9, 6)], r[3])
    c.poly([(13.5, 9), (11.5, 12.5), (6, 12.5), (9.5, 9.5)], r[1])
    c.rect(6, 12, 11.5, 12.5, r[0])
    for i, metal in enumerate(flecks):
        m = _r(metal)
        for x, y in ((6.5, 7.5), (10, 7.5), (8.5, 10.5), (5.5, 10))[: 2 + len(flecks) % 2 + 2]:
            c.rect(x, y, x + 1.3, y + 1.3, m[3])
            c.rect(x, y, x + 0.6, y + 0.6, m[4])
    return c.image()


def kit_icons(size):
    icons = {"stick": stick(size), "gear": gear(size), "wire": wire(size), "circuit": circuit(size),
             "linkage": linkage(size),
             "coal": lump(size, "coal"), "charcoal": lump(size, "bark"),
             "sulfur": lump(size, "sulfur"), "quartz": lump(size, "quartz"),
             "bucket": bucket(size), "boat": boat(size), "shears": shears(size), "plate": plate(size, "iron"), "iron_tube": tube(size, "iron")}
    for name, liquid in BUCKET_LIQUIDS.items():
        icons[name] = bucket(size, liquid)
    for metal in ("copper", "iron", "tin", "zinc", "nickel"):
        icons[metal + "_ore"] = lump(size, "slate", (metal,))
    for metal in ("copper", "iron"):
        icons.update({f"{metal}_dust": dust(size, metal), f"{metal}_plate": plate(size, metal),
                      f"{metal}_rod": rod(size, metal)})
        icons[metal + "_ingot"] = ingot(size, metal)
        icons[metal + "_pick"] = pick(size, metal)
        icons[metal + "_axe"] = axe(size, metal)
        icons[metal + "_shovel"] = shovel(size, metal)
    icons["wooden_pick"] = pick(size, "wood")
    icons["wooden_axe"] = axe(size, "wood")
    icons["wooden_shovel"] = shovel(size, "wood")
    return icons


BUCKET_LIQUIDS = {
    "bucket_water": ("#2f7fd8", "#5aa8ee", "#a8d4ff"),
    "bucket_lava": ("#b02a08", "#f06a18", "#ffd070"),
    "bucket_hydrogen": ("#58c8d8", "#8ee4ee", "#d4f8fc"),
    "bucket_oxygen": ("#8aa8e0", "#b8cef0", "#eef4ff"),
    "bucket_crude_oil": ("#14100c", "#2a2218", "#5a4a34"),
    "bucket_residue_k3": ("#2a1410", "#4a2418", "#7a4a30"),
    "bucket_heavy_oil": ("#3a2410", "#6a4018", "#a8702c"),
    "bucket_bitumen": ("#08080a", "#16161a", "#34343c"),
    "bucket_naphtha": ("#c8a84a", "#e6cc6a", "#fff0a8"),
}
