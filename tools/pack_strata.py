"""Sedimentary strata cubes: limestone, sandstone, permafrost, silt and moss stone.
All deterministic noise on the 16-px tile; ramps are written as hex lists."""
from pack_palette import RAMPS, TILE, fbm, h, noise_tile, pick
from pack_terrain import stone


def _ramp(*codes):
    return [tuple(int(c[i:i + 2], 16) for i in (1, 3, 5)) + (255,) for c in codes]


LIME = _ramp("#8a8068", "#b0a688", "#cfc6a4", "#e6dfc0", "#f4efd8")
SAND = _ramp("#9c7a4c", "#b8935a", "#d2ac6c", "#e4c486", "#f0d8a2")
FROZEN = _ramp("#3a4452", "#505e70", "#68788c", "#8496a8", "#a8bacb")
SILT = _ramp("#2a2622", "#3a342e", "#4e463e", "#625a50", "#7a7064")


def limestone():
    img = noise_tile(LIME, 601, bias=0.05, contrast=0.8)
    for y in range(TILE):
        for x in range(TILE):
            if (y + int(h(x // 5, 0, 602) * 3)) % 6 == 0:  # faint bedding line
                img.putpixel((x, y), pick(LIME, fbm(x, y, 603) - 0.18))
            if h(x, y, 604) > 0.985:  # tiny fossil fleck
                img.putpixel((x, y), LIME[1])
    return img


def sandstone():
    img = noise_tile(SAND, 605, contrast=0.6)
    for y in range(TILE):
        band = (y // 3) % 3  # horizontal bands: dark, mid, light
        for x in range(TILE):
            v = 0.28 + 0.22 * band + (fbm(x, y, 606) - 0.5) * 0.35
            img.putpixel((x, y), pick(SAND, v))
        if y % 3 == 0:
            for x in range(0, TILE, 2):
                img.putpixel((x, y), SAND[0 if band == 0 else 1])
    return img


def permafrost():
    img = noise_tile(FROZEN, 607, bias=-0.02, contrast=1.1)
    for y in range(TILE):
        for x in range(TILE):
            if h(x, y, 608) > 0.955:  # ice flecks
                img.putpixel((x, y), RAMPS["snow"][3])
            elif (x + 2 * y) % 11 == 0:
                img.putpixel((x, y), pick(FROZEN, fbm(x, y, 609) - 0.15))
    return img


def silt():
    img = noise_tile(SILT, 610, contrast=0.7)
    for y in range(TILE):
        for x in range(TILE):
            if h(x, y, 611) > 0.93:
                img.putpixel((x, y), SILT[3 + (h(x, y, 612) > 0.6)])
    return img


def moss_stone():
    img = stone(613)
    leaf = RAMPS["leaf"]
    for y in range(TILE):
        for x in range(TILE):
            m = fbm(x, y, 614) + (0.18 if y < 6 else 0)
            if m > 0.62:
                img.putpixel((x, y), pick(leaf, 0.25 + (m - 0.62) * 2.2))
    return img


def strata_tiles():
    return {"limestone": limestone(), "sandstone": sandstone(), "permafrost": permafrost(),
            "silt": silt(), "moss_stone": moss_stone()}
