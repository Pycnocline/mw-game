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
