"""Cable and pipe tubes in eight tiers, t0 to t7. Color says what flows (amber
power, green items, blue fluids); the housing says how capable: plain tube,
steel sleeves, tin, copper, gold, bright steel, violet and finally a cyan-lit
core. Thickness depends on the kind only, so mesh radii never change by tier."""
from pack_palette import RAMPS, TILE, new_tile

SPAN = {"cable": (5, 11), "pipe": (4, 12), "fluid_pipe": (4, 12)}  # rows, end exclusive
RADIUS = {"cable": 3, "pipe": 4, "fluid_pipe": 4}
TIERS = 8
# tier -> (rim ramp or None for the tube's own dark edge, sleeves, double chevrons, glow)
LOOK = {
    0: (None, None, False, False), 1: (None, "steel", False, False),
    2: ("tin", "steel", False, False), 3: ("copper", "copper", False, False),
    4: ("gold", "gold", True, False), 5: ("steel", "hull", True, False),
    6: ("violet", "violet", True, True), 7: ("glow", "glow", True, True),
}


def _rim(tier, ramp):
    name = LOOK[tier][0]
    return (ramp[0], ramp[0]) if name is None else (RAMPS[name][3], RAMPS[name][1])


def tube_arm(ramp, tier, kind):
    img = new_tile()
    lo, hi = SPAN[kind]
    _, sleeve, double, glow = LOOK[tier]
    top, bottom = _rim(tier, ramp)
    mid = (lo + hi) // 2
    for y in range(lo, hi):
        for x in range(TILE):
            if y == lo:
                c = top
            elif y == hi - 1:
                c = bottom
            elif glow and mid - 1 <= y <= mid:
                c = RAMPS["glow"][4] if tier == 7 else ramp[4]
            else:
                c = ramp[4] if y == lo + 1 else ramp[3] if y < mid else ramp[2]
            img.putpixel((x, y), c)
    for x in range(1, TILE - 1, 5):
        for px, py in ((x, mid - 1), (x + 1, mid), (x, mid + 1)):
            img.putpixel((px, py), ramp[0])
            if double:
                img.putpixel((px + 2, py), ramp[0])
    if sleeve:
        s = RAMPS[sleeve]
        for x in (0, 1, TILE - 2, TILE - 1):
            for y in range(lo - 1, hi + 1):
                img.putpixel((x, y), s[3] if x in (0, TILE - 1) else s[1] if y in (lo - 1, hi) else s[2])
    return img


def tube_core(ramp, tier, kind):
    img = new_tile()
    lo, hi = SPAN[kind]
    top, bottom = _rim(tier, ramp)
    mid = (lo + hi) // 2
    for y in range(lo, hi):
        for x in range(lo, hi):
            edge = x in (lo, hi - 1) or y in (lo, hi - 1)
            if edge:
                c = top if y < mid else bottom
            else:
                hot = (x - lo, y - lo) in ((1, 1), (2, 1), (1, 2))
                c = ramp[4] if hot else ramp[3] if y < mid else ramp[2]
            img.putpixel((x, y), c)
    cx = (lo + hi) // 2
    for dx, dy in ((0, -1), (-1, 0), (1, 0), (0, 1)):
        img.putpixel((cx + dx, cx + dy), ramp[0])
    img.putpixel((cx, cx), RAMPS["glow"][4] if tier == 7 else ramp[4])
    return img
