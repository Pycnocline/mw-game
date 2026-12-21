"""Strata cubes and deep-ruin blocks for sizes above 16 px. Palettes, seeds and
layout match `pack_strata` and `pack_ruins`; pixels sample continuous noise, mortar
joints keep their width in design units, and rune rings are anti-aliased by sampling."""
from pack_palette import RAMPS, h, pick, vnoise_f
from pack_ruins import HULL_DARK, MORTAR, RUNES, STONE
from pack_strata import FROZEN, LIME, SAND, SILT
from pack_terrain_hd import Grid, stone as stone_hd


def _base(size, colors, seed, bias=0.0, contrast=1.0):
    g = Grid(size, seed)
    for x, y, xd, yd in g.each():
        g.img.putpixel((x, y), pick(colors, (g.fbm(x, y, xd, yd) - 0.5) * contrast + 0.5 + bias))
    return g


def strata(size):
    li = _base(size, LIME, 601, 0.05, 0.8)
    for x, y, xd, yd in li.each():
        if (yd + h(int(xd // 5), 0, 602) * 3) % 6 < 1:  # faint bedding line
            li.img.putpixel((x, y), pick(LIME, li.fbm(x, y, xd, yd, 603) - 0.18))
        if li.cell(xd, yd, 2, 3) > 0.985:  # tiny fossil fleck
            li.img.putpixel((x, y), LIME[1])
    sa = Grid(size, 605)
    for x, y, xd, yd in sa.each():
        band = int(yd // 3) % 3
        v = 0.28 + 0.22 * band + (sa.fbm(x, y, xd, yd, 606) - 0.5) * 0.35
        if yd % 3 < 0.6 and int(xd) % 2 == 0:
            v = 0.0 if band == 0 else 0.2
        sa.img.putpixel((x, y), pick(SAND, v))
    pf = _base(size, FROZEN, 607, -0.02, 1.1)
    for x, y, xd, yd in pf.each():
        if pf.cell(xd, yd, 2, 1) > 0.955:  # ice flecks
            pf.img.putpixel((x, y), RAMPS["snow"][3])
        elif (xd + 2 * yd) % 11 < 0.8:
            pf.img.putpixel((x, y), pick(FROZEN, pf.fbm(x, y, xd, yd, 609) - 0.15))
    si = _base(size, SILT, 610, 0, 0.7)
    for x, y, xd, yd in si.each():
        if si.cell(xd, yd, 2, 1) > 0.93:
            si.img.putpixel((x, y), SILT[3 + (si.cell(xd, yd, 2, 2) > 0.6)])
    ms = stone_hd(size, 613)
    g = Grid(size, 614)
    for x, y, xd, yd in g.each():
        m = g.fbm(x, y, xd, yd) + (0.18 if yd < 6 else 0)
        if m > 0.62:
            ms.putpixel((x, y), pick(RAMPS["leaf"], 0.25 + (m - 0.62) * 2.2))
    return {"limestone": li.img, "sandstone": sa.img, "permafrost": pf.img, "silt": si.img, "moss_stone": ms}


def _moss(g, seed, chance):
    for x, y, xd, yd in g.each():
        if g.cell(xd, yd, 2, seed) > 1 - chance and yd % 4 < 3:
            g.img.putpixel((x, y), RAMPS["leaf"][1 + int(g.cell(xd, yd, 2, seed + 1) * 2)])


def brick(size, seed=701, cracked=False):
    g = Grid(size, seed)
    for x, y, xd, yd in g.each():
        row = int(yd // 4)
        xx = (xd + (4 if row % 2 else 0)) % 8
        if yd % 4 >= 3 or xx >= 7:
            g.img.putpixel((x, y), MORTAR)
        else:
            lit = 0.12 if yd % 4 < 1 else 0  # lit top edge of each brick
            g.img.putpixel((x, y), pick(STONE, g.fbm(x, y, xd, yd) * 0.8 + lit))
    if cracked:
        for x, y, xd, yd in g.each():
            t = xd - 2
            line = 1 + t + (vnoise_f(xd, yd, seed + 4, 2) - 0.5) * 2.5
            if 0 <= t < 14 and abs(yd - line) < 0.55:
                g.img.putpixel((x, y), HULL_DARK)
            elif 0 <= t < 14 and abs(yd - line - 0.9) < 0.45 and h(x, y, seed) > 0.4:
                g.img.putpixel((x, y), STONE[1])
    _moss(g, seed + 9, 0.05)
    return g.img


def floor(size):
    g = Grid(size, 711)
    for x, y, xd, yd in g.each():
        if xd % 8 >= 7 or yd % 8 >= 7:
            g.img.putpixel((x, y), MORTAR)
        else:
            worn = 0.25 if 2 <= xd % 8 < 6 and 2 <= yd % 8 < 6 else 0
            g.img.putpixel((x, y), pick(STONE, g.fbm(x, y, xd, yd) * 0.7 + worn))
    _moss(g, 712, 0.04)
    return g.img


def pillar(size):
    side, top = Grid(size, 721), Grid(size, 722)
    for x, y, xd, yd in side.each():
        flute = 1 <= xd % 4 < 3
        shade = 0.55 + 0.1 * (1 - abs(xd % 4 - 2)) if flute else 0.3 + side.grain(x, y) * 0.2
        c = pick(STONE, shade)
        if yd < 2 or yd >= 14:
            c = STONE[4] if yd < 2 else STONE[1]  # capital and base
        side.img.putpixel((x, y), c)
    for x, y, xd, yd in top.each():
        d = ((xd - 8) ** 2 + (yd - 8) ** 2) ** 0.5
        top.img.putpixel((x, y), STONE[0] if d > 7.2 else STONE[3] if d > 5 else pick(STONE, 0.5 + top.grain(x, y) * 0.2))
    return side.img, top.img


def door(size, tier):
    r = RUNES[tier]
    g = _base(size, STONE, 730 + tier, 0, 0.7)
    for x, y, xd, yd in g.each():
        if min(xd, yd, 16 - xd, 16 - yd) < 2:
            g.img.putpixel((x, y), MORTAR)
        d = ((xd - 8) ** 2 + (yd - 8) ** 2) ** 0.5
        if 4.2 < d < 5.4:
            g.img.putpixel((x, y), r[3])
        for k in range(tier):  # one pip per tier
            px = 7 + k * 2 - (tier - 1)
            if px <= xd < px + 1 and 7 <= yd < 9:
                g.img.putpixel((x, y), r[4])
    return g.img


def marker(size):
    img = brick(size, 741)
    k = 16 / size
    for y in range(int(5 / k)):
        for x in range(size):
            xd, yd = (x + 0.5) * k, (y + 0.5) * k
            if (xd * 7 + yd * 3) % 11 < 4 + yd:
                img.putpixel((x, y), (0, 0, 0, 0) if yd < 2 else MORTAR)
    return img


def stair(size):
    g = Grid(size, 751)
    for x, y, xd, yd in g.each():
        step = int(yd // 4)
        g.img.putpixel((x, y), MORTAR if yd % 4 >= 3 else pick(STONE, 0.35 + step * 0.12 + g.grain(x, y) * 0.2))
    return g.img


def site_tiles_hd(size):
    side, top = pillar(size)
    out = {**strata(size), "ruin_brick": brick(size), "ruin_brick_cracked": brick(size, 702, True),
           "ruin_floor": floor(size), "ruin_pillar_side": side, "ruin_pillar_top": top,
           "ruin_marker": marker(size), "ruin_stair": stair(size)}
    out.update({f"ruin_door_t{t}": door(size, t) for t in (1, 2, 3)})
    return out
