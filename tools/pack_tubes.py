"""Cable and pipe tubes in eight tiers, t0 to t7, drawn as dark open lattices:
black-steel rails above and below, cross braces between them and a dim glowing
core. The core color says what flows (amber power, green items, blue fluids);
the rail highlight says the tier. Thickness depends on the kind only, so mesh
radii never change by tier."""
from pack_palette import RAMPS, TILE, new_tile

HULL = RAMPS["hull"]
SPAN = {"cable": (5, 11), "pipe": (4, 12), "fluid_pipe": (4, 12)}  # rows, end exclusive
RADIUS = {"cable": 3, "pipe": 4, "fluid_pipe": 4}
TIERS = 8
# tier -> (rail highlight ramp, brace spacing in px, core brightness index)
LOOK = {
    0: (None, 8, 1), 1: ("steel", 8, 1), 2: ("tin", 6, 1), 3: ("copper", 6, 2),
    4: ("gold", 5, 2), 5: ("pearl", 5, 2), 6: ("violet", 4, 3), 7: ("glow", 4, 3),
}


def _rail(tier):
    name = LOOK[tier][0]
    return (HULL[3], HULL[4]) if name is None else (RAMPS[name][2], RAMPS[name][3])


def tube_arm(ramp, tier, kind):
    img = new_tile()
    lo, hi = SPAN[kind]
    _, gap, bright = LOOK[tier]
    shade, light = _rail(tier)
    mid = (lo + hi) // 2
    for x in range(TILE):
        img.putpixel((x, lo), HULL[0])
        img.putpixel((x, lo + 1), light if x % 2 == 0 else shade)
        img.putpixel((x, hi - 1), HULL[0])
        img.putpixel((x, hi - 2), shade if x % 2 == 0 else HULL[2])
        for y in range(lo + 2, hi - 2):
            img.putpixel((x, y), HULL[1])
    for x in range(TILE):  # the glowing core runs through the middle
        for y in range(mid - 1, mid + (1 if hi - lo <= 6 else 1)):
            img.putpixel((x, y), ramp[bright])
        if bright >= 2 and x % 3 == 0:
            img.putpixel((x, mid - 1), ramp[min(4, bright + 1)])
    for x0 in range(gap // 2, TILE, gap):  # diagonal cross braces
        for k in range(hi - lo - 4):
            for x in (x0 + k, x0 + (hi - lo - 5 - k)):
                if 0 <= x < TILE:
                    img.putpixel((x, lo + 2 + k), HULL[0])
        for y in range(lo + 2, hi - 2):
            if 0 <= x0 < TILE and img.getpixel((x0, y)) == HULL[1]:
                img.putpixel((x0, y), HULL[2])
    return img


def tube_core(ramp, tier, kind):
    """A dark frame cube with bright corner posts and a glowing center."""
    img = new_tile()
    lo, hi = SPAN[kind]
    shade, light = _rail(tier)
    mid = (lo + hi) // 2
    for y in range(lo, hi):
        for x in range(lo, hi):
            edge = x in (lo, hi - 1) or y in (lo, hi - 1)
            img.putpixel((x, y), HULL[0] if edge else HULL[1])
    for p in ((lo + 1, lo + 1), (hi - 2, lo + 1), (lo + 1, hi - 2), (hi - 2, hi - 2)):
        img.putpixel(p, light)
    for x in range(lo + 1, hi - 1):
        img.putpixel((x, lo + 1), shade if x not in (lo + 1, hi - 2) else light)
    bright = LOOK[tier][2]
    for dx, dy in ((0, 0), (-1, 0), (0, -1), (-1, -1)):
        img.putpixel((mid + dx, mid + dy), ramp[bright])
    img.putpixel((mid - 1, mid - 1), ramp[min(4, bright + 1)])
    return img
