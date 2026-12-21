"""Biome surfaces, trees, loam, crystal seed and planter bed for sizes above 16 px.
Same palettes and seeds as `pack_world`; every pixel samples continuous noise in
design units (see `pack_terrain_hd`), so finer sizes get finer grain, not bigger blocks."""
from pack_palette import RAMPS, h, pick, vnoise_f
from pack_terrain_hd import Grid
from pack_world import BIRCH, GRAVEL, MOSSY, NEEDLE, PINE, SURFACES, STEAM, STRAW


def _base(size, colors, seed, bias=0.0, contrast=1.0):
    g = Grid(size, seed)
    for x, y, xd, yd in g.each():
        g.img.putpixel((x, y), pick(colors, (g.fbm(x, y, xd, yd) - 0.5) * contrast + 0.5 + bias))
    return g


def _flecks(g, colors, salt, chance):
    for x, y, xd, yd in g.each():
        if g.cell(xd, yd, 2, salt) > 1 - chance:
            g.img.putpixel((x, y), colors[int(g.cell(xd, yd, 2, salt + 1) * len(colors))])


def surfaces(size):
    hl = _base(size, RAMPS["leaf"], 601, -0.05, 1.1)
    _flecks(hl, (RAMPS["slate"][3], RAMPS["slate"][4]), 602, 0.06)
    rb = _base(size, RAMPS["sand"], 603, 0, 0.9)
    _flecks(rb, (RAMPS["leaf"][2], RAMPS["leaf"][3], GRAVEL[3]), 604, 0.16)
    wl = _base(size, MOSSY, 605, 0, 1.2)
    for x, y, xd, yd in wl.each():
        if vnoise_f(xd, yd, 606, 3) < 0.3:  # standing water pockets
            wl.img.putpixel((x, y), RAMPS["water"][1 + int(xd + yd) % 2])
    gf = _base(size, GRAVEL, 607, 0, 1.3)
    for x, y, xd, yd in gf.each():
        if h(int(xd // 3), int(yd // 3), 608) > 0.55 and (xd % 3 > 2.15 or yd % 3 > 2.15):
            gf.img.putpixel((x, y), GRAVEL[0])  # flat stones with dark joints
    sr = _base(size, RAMPS["snow"], 609, 0, 0.8)
    for x, y, xd, yd in sr.each():
        if (xd + yd * 2) % 7 < 0.7 and vnoise_f(xd, yd, 610, 4) > 0.35:
            sr.img.putpixel((x, y), RAMPS["frost"][3])  # wind-carved ripples
    ds = _base(size, STRAW, 611, 0, 1.1)
    for x, y, xd, yd in ds.each():
        if xd % 3 < 1 and (yd + h(int(xd // 3), 0, 612) * 8) % 5 < 1.5:
            ds.img.putpixel((x, y), STRAW[0])  # dry stalks
    bo = _base(size, NEEDLE, 613, 0, 1.2)
    _flecks(bo, (RAMPS["bark"][3], RAMPS["bark"][4], RAMPS["wood"][2]), 614, 0.14)
    return {f"biome_surface_{n}": t.img for n, t in zip(SURFACES, (hl, rb, wl, gf, sr, ds, bo))}


def _log(size, colors, seed, twist, pale):
    side, top = Grid(size, seed), Grid(size, seed + 1)
    for x, y, xd, yd in side.each():
        xx = xd + twist * vnoise_f(xd, yd, seed + 3, 4) * 3
        grain = 0.35 * (1 if xx % 4 < 2 else 0.2) + h(x, y // 2 if size == 16 else y, seed) * 0.3
        if pale and h(int(xd // 2), int(yd // 3), seed + 5) > 0.82 and vnoise_f(xd, yd, seed + 6, 2) > 0.4:
            grain = 0.0  # dark birch bark scars
        side.img.putpixel((x, y), pick(colors, grain + (0.1 if pale else 0)))
    for x, y, xd, yd in top.each():
        d = max(abs(xd - 8), abs(yd - 8)) + (vnoise_f(xd, yd, seed + 8, 4) - 0.5) * 0.6
        ring = 0.5 + 0.3 * (1 if int(d) % 3 == 0 else -0.4) + h(x, y, seed + 7) * 0.15
        top.img.putpixel((x, y), pick(colors if d > 6 else RAMPS["wood"], ring))
    return side.img, top.img


def _leaves(size, kind):
    seed = {"birch": 631, "pine": 641, "steam": 651}[kind]
    gap = {"birch": 0.28, "pine": 0.18, "steam": 0.22}[kind]
    shift = {"birch": 0.12, "pine": -0.2, "steam": 0.0}[kind]
    g = Grid(size, seed)
    for x, y, xd, yd in g.each():
        if g.cell(xd, yd, 2, 0) <= gap:
            continue
        v = g.fbm(x, y, xd, yd, seed + 1) + shift
        if kind == "pine" and (xd + yd) % 4 < 1:
            v -= 0.25  # needle rows
        if kind == "steam" and (int(xd // 3) + int(yd // 3)) % 2 == 0:
            v += 0.18  # broad lobes
        g.img.putpixel((x, y), pick(RAMPS["gray_tint"], v))
    return g.img


def trees(size):
    out = {}
    for i, (name, colors, twist, pale) in enumerate((("birch", BIRCH, 0, True), ("pine", PINE, 0, False),
                                                    ("steam", STEAM, 1, False))):
        side, top = _log(size, colors, 621 + 2 * i, twist, pale)
        out[f"log_{name}_side"], out[f"log_{name}_top"] = side, top
        out[f"leaves_{name}"] = _leaves(size, name)
    return out


def loam(size):
    g = _base(size, RAMPS["soil"], 661, -0.15, 1.1)
    _flecks(g, (RAMPS["bark"][0], RAMPS["bark"][1]), 662, 0.18)
    _flecks(g, (RAMPS["wood"][3],), 664, 0.03)
    return g.img


def crystal_seed(size):
    g = _base(size, RAMPS["slate"], 681, 0, 1.1)
    cr = RAMPS["violet"]
    for cx, top, w in ((6, 3, 3), (10, 6, 2), (8, 9, 3)):
        for x, y, xd, yd in g.each():
            if top <= yd < top + 6 and cx - w / 2 <= xd < cx + w / 2:
                g.img.putpixel((x, y), cr[4] if xd < cx - w / 2 + 1 else cr[3] if yd < top + 3 else cr[2])
    return g.img


def planter(size):
    top, side = Grid(size, 691), Grid(size, 693)
    for x, y, xd, yd in top.each():
        frame = min(xd, yd, 16 - xd, 16 - yd) < 2
        top.img.putpixel((x, y), pick(RAMPS["wood"], 0.4 + top.fbm(x, y, xd, yd) * 0.4) if frame
                         else pick(RAMPS["soil"], 0.2 + top.fbm(x, y, xd, yd, 692) * 0.6))
    for x, y, xd, yd in side.each():
        band = yd < 3 or yd > 13
        side.img.putpixel((x, y), pick(RAMPS["wood"], 0.45 + side.fbm(x, y, xd, yd) * 0.4) if band
                          else pick(RAMPS["soil"], 0.15 + side.fbm(x, y, xd, yd, 694) * 0.4))
    for px, py in ((4, 5), (8, 9), (11, 4), (5, 11)):
        for x, y, xd, yd in top.each():
            if abs(xd - px - 0.5) < 0.5 and py - 1 <= yd < py + 1:
                top.img.putpixel((x, y), RAMPS["leaf"][4 if yd < py else 3])
    return top.img, side.img


def world_tiles_hd(size):
    out = {**surfaces(size), **trees(size), "topsoil_loam": loam(size), "crystal_seed": crystal_seed(size)}
    out["planter_bed_top"], out["planter_bed_side"] = planter(size)
    return out
