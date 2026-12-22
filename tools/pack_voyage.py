"""Voyage capsule parts and the return beacon. Deterministic 16 px art."""
from pack_palette import RAMPS, TILE, h, new_tile, pick

STEEL, COPPER, AMBER, GLOW = RAMPS["steel"], RAMPS["copper"], RAMPS["amber"], RAMPS["glow"]


def _plate(ramp, seed, level=0.55):
    """A riveted panel with a darker seam around it."""
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            edge = x in (0, TILE - 1) or y in (0, TILE - 1)
            tone = level - 0.3 if edge else level + (h(x, y // 3, seed) - 0.5) * 0.16
            img.putpixel((x, y), pick(ramp, tone))
    for x in (2, TILE - 3):
        for y in (2, TILE - 3):
            img.putpixel((x, y), ramp[4])
    return img


def voyage_tiles():
    pad = _plate(STEEL, 901, 0.35)
    for i in range(2, TILE - 2):  # hazard marks along the diagonals
        for x in (i, TILE - 1 - i):
            pad.putpixel((x, i), AMBER[3 if i % 4 < 2 else 1])
    console = _plate(STEEL, 902)
    for y in range(3, 10):
        for x in range(3, 13):
            console.putpixel((x, y), GLOW[3 if (y % 3 == 0 and x < 11) else 1])
    for x, shade in ((4, AMBER[3]), (7, GLOW[4]), (10, COPPER[3])):
        console.putpixel((x, 12), shade)
        console.putpixel((x + 1, 12), shade)
    tank = _plate(COPPER, 903)
    for y in (4, 11):
        for x in range(TILE):
            tank.putpixel((x, y), STEEL[3 if x % 4 else 4])
    hull = _plate(STEEL, 904, 0.7)
    for y in range(4, 12):
        for x in range(4, 12):
            d = (x - 7.5) ** 2 + (y - 7.5) ** 2
            if d < 16:
                hull.putpixel((x, y), GLOW[2] if d < 7 else STEEL[1])
    nose = _plate(AMBER, 905)
    for row in range(3, 13):
        half = (row - 3) // 2 + 1
        for x in range(8 - half, 8 + half):
            nose.putpixel((x, row), AMBER[4 if x < 8 else 3])
    beacon = _plate(STEEL, 906, 0.3)
    for y in range(TILE):
        for x in range(TILE):
            d = abs(x - 7.5) + abs(y - 7.5)
            if d < 7:
                beacon.putpixel((x, y), GLOW[4] if d < 3 else GLOW[2 + int(d) % 2])
    return {"voyage_pad": pad, "voyage_console": console, "voyage_tank": tank, "voyage_hull": hull,
            "voyage_nose": nose, "voyage_beacon": beacon}


def voyage_blocks():
    b = {n: {"model": "faces", "faces": {"all": n}} for n in voyage_tiles()}
    b["voyage_beacon"]["light"] = {"level": 10, "color": "#7eeaf0"}
    return b
