"""Cable and pipe tubes in eight tiers, t0 to t7, drawn as dark open lattices:
black-steel rails above and below, cross braces between them and a dim glowing
core. The core color says what flows (amber power, green items, blue fluids);
the rail highlight says the tier. Thickness depends on the kind only, so mesh
radii never change by tier. Drawn in design units, so any tile size works."""
from pack_canvas import Canvas
from pack_palette import RAMPS

HULL = RAMPS["hull"]
SPAN = {"cable": (5, 11), "pipe": (4, 12), "fluid_pipe": (4, 12)}  # rows, end exclusive
RADIUS = {"cable": 3, "pipe": 4, "fluid_pipe": 4}
TIERS = 8
# tier -> (rail highlight ramp, brace spacing in design units, core brightness index)
LOOK = {
    0: (None, 8, 1), 1: ("steel", 8, 1), 2: ("tin", 6, 1), 3: ("copper", 6, 2),
    4: ("gold", 5, 2), 5: ("pearl", 5, 2), 6: ("violet", 4, 3), 7: ("glow", 4, 3),
}


def _rail(tier):
    name = LOOK[tier][0]
    return (HULL[3], HULL[4]) if name is None else (RAMPS[name][2], RAMPS[name][3])


def tube_arm(size, ramp, tier, kind):
    c = Canvas(size)
    lo, hi = SPAN[kind]
    _, gap, bright = LOOK[tier]
    shade, light = _rail(tier)
    mid = (lo + hi) // 2
    c.rect(0, lo, 16, hi, HULL[1])
    c.rect(0, lo, 16, lo + 1, HULL[0])
    c.rect(0, hi - 1, 16, hi, HULL[0])
    for x in range(0, 16):  # rail studs alternate light and shade
        c.rect(x, lo + 1, x + 1, lo + 2, light if x % 2 == 0 else shade)
        c.rect(x, hi - 2, x + 1, hi - 1, shade if x % 2 == 0 else HULL[2])
    c.rect(0, mid - 1, 16, mid + 1, ramp[bright])  # the glowing core runs through
    if bright >= 2:
        for x in range(0, 16, 3):
            c.rect(x, mid - 1, x + 1, mid, ramp[min(4, bright + 1)])
    inner = hi - lo - 4
    x0 = gap // 2
    while x0 < 16:  # diagonal cross braces
        c.line((x0, lo + 2), (x0 + inner, lo + 2 + inner), 1, HULL[0])
        c.line((x0 + inner, lo + 2), (x0, lo + 2 + inner), 1, HULL[0])
        x0 += gap
    c.bloom(0.35, 150)
    return c.image()


def tube_core(size, ramp, tier, kind):
    """A dark frame cube with bright corner posts and a glowing center."""
    c = Canvas(size)
    lo, hi = SPAN[kind]
    shade, light = _rail(tier)
    mid = (lo + hi) // 2
    c.rect(lo, lo, hi, hi, HULL[0])
    c.rect(lo + 1, lo + 1, hi - 1, hi - 1, HULL[1])
    c.rect(lo + 1, lo + 1, hi - 1, lo + 2, shade)
    for x, y in ((lo + 1, lo + 1), (hi - 2, lo + 1), (lo + 1, hi - 2), (hi - 2, hi - 2)):
        c.pixel(x, y, light)
    bright = LOOK[tier][2]
    c.rect(mid - 1, mid - 1, mid + 1, mid + 1, ramp[bright])
    c.pixel(mid - 1, mid - 1, ramp[min(4, bright + 1)])
    c.bloom(0.45, 150)
    return c.image()


def tube_ring(size, tier):
    """Collar ring texture: the tier's rail color with three notches that spell the
    tier number in binary (bright = 1), so tiers can be counted up close."""
    c = Canvas(size)
    name = LOOK[tier][0]
    ramp = HULL if name is None else RAMPS[name]
    c.rect(0, 0, 16, 16, ramp[2])
    c.rect(0, 0, 16, 2, ramp[3])
    c.rect(0, 14, 16, 16, ramp[1])
    for bit, x in enumerate((3, 7, 11)):
        c.rect(x, 6, x + 2, 10, ramp[4] if tier >> bit & 1 else HULL[0])
    return c.image()


def _fill(c, x0, y0, x1, y1, top, bottom):
    """Vertical gradient in high detail, a flat fill at 16 pixels."""
    if c.hd:
        c.gradient(x0, y0, x1, y1, top, bottom)
    else:
        c.rect(x0, y0, x1, y1, top)


def tube_rail3d(size, tier):
    """Opaque rail texture for the 3D boxes: black steel with a tier-colored bevel.
    Every pixel is filled, so thin boxes never show holes. Studs are recessed
    (dark top, lit lower lip) and the bevel carries a thin specular line."""
    c = Canvas(size)
    shade, light = _rail(tier)
    _fill(c, 0, 0, 16, 16, HULL[2], HULL[1])
    c.rect(0, 0, 16, 3, light)
    c.rect(0, 3, 16, 5, shade)
    c.rect(0, 13, 16, 16, HULL[0])
    if c.hd:
        c.rect(0, 0.5, 16, 1, _lift(light))
    for x in range(0, 16, 4):
        c.rect(x, 6, x + 2, 11, HULL[0])
        c.rect(x, 6.5, x + 2, 10.5, HULL[1])
        c.rect(x, 10.5, x + 2, 11, HULL[3])
    return c.image()


def _lift(color, t=0.4):
    return tuple(round(v + (255 - v) * t) for v in color[:3]) + (255,)


def tube_cube3d(size, ramp, tier):
    """Opaque core cube texture: a steel frame around a recessed glowing window
    that carries a soft inner glow and one diagonal reflection."""
    c = Canvas(size)
    shade, light = _rail(tier)
    bright = LOOK[tier][2]
    _fill(c, 0, 0, 16, 16, HULL[2], HULL[1])
    c.rect(0, 0, 16, 2, light)
    c.rect(0, 14, 16, 16, HULL[0])
    c.rect(0, 0, 2, 16, shade)
    c.rect(14, 0, 16, 16, HULL[0])
    c.rect(3.5, 3.5, 12.5, 12.5, HULL[0])
    c.rect(4, 4, 12, 12, HULL[3])
    c.rect(4, 4, 12, 5, HULL[0])
    c.rect(4, 4, 5, 12, HULL[0])
    _fill(c, 5, 5, 11.5, 11.5, ramp[min(4, bright + 1)], ramp[bright])
    c.rect(6, 6, 10, 8, ramp[min(4, bright + 1)])
    if c.hd:
        c.line((5.5, 9), (9, 5.5), 0.6, _lift(ramp[min(4, bright + 1)], 0.55))
    c.bloom(0.45, 150)
    return c.image()


def tube_glow3d(size, ramp, tier):
    """Opaque glowing inner line: a ramp color, brighter along the middle."""
    c = Canvas(size)
    bright = LOOK[tier][2]
    c.rect(0, 0, 16, 16, ramp[bright])
    _fill(c, 0, 3, 16, 13, ramp[bright], ramp[min(4, bright + 1)])
    c.rect(0, 5, 16, 8, ramp[min(4, bright + 1)])
    return c.image()


def flow_arrow(size):
    """White arrow on transparent, pointing up the v axis. The renderer tints and
    turns it per instance, so it carries no color of its own."""
    c = Canvas(size)
    white = (255, 255, 255, 255)
    c.poly([(8, 2), (13, 8), (10, 8), (10, 14), (6, 14), (6, 8), (3, 8)], white)
    return c.image()
