"""Vault network block textures drawn natively at any tile size.

Devices wear the same pearl casing, recessed glass screen and status lights as the
machines (`pack_surface`); the accent ramp says which network a block belongs to,
and a small symmetric glyph derived from the block name tells blocks of one
family apart. Plain blocks (families, ores, glass) are accent-colored noise with a
lit top-left edge. Line arms and cores come from `pack_tubes`."""
from PIL import Image

from pack_palette import RAMPS, h
from pack_surface import casing, status, window
from pack_terrain_hd import Grid
from pack_vault import seed_of
from pack_vault_ae import ae_fronts
from vault_blocks_data import HIGH_DEVICES, DEVICES, FAMILIES, GLASS, ORES, PLAIN, TIERS

PEARL = RAMPS["pearl"]


def _glyph(c, name, accent):
    """Left-right symmetric 4 x 3 glyph of 2 x 2 unit cells inside the screen."""
    s = seed_of(name)
    cells = [[h(col, r, s) > 0.5 for col in range(2)] for r in range(3)]
    if not any(any(r) for r in cells):
        cells[1][0] = True
    for r in range(3):
        for col in range(4):
            if cells[r][col if col < 2 else 3 - col]:
                x, y = 4 + 2 * col, 4 + 2 * r
                c.rect(x, y, x + 2, y + 2, accent[4 if r < 2 else 3])
                c.rect(x, y, x + 2, y + 0.5, accent[4])


def front(size, key, accent):
    c = casing(size, "front", accent)
    window(c, 3, 3, 13, 11)
    _glyph(c, key, accent)
    status(c, 12, accent)
    c.bloom(0.5)
    return c.image()


def tier_side(size, key, accent):
    c = casing(size, "side", accent)
    tier = int(key.rsplit("_t", 1)[1]) if "_t" in key else 0
    for i in range(tier):  # one bright bar per tier above the vents
        c.rect(4 + 3 * i, 2.6, 6 + 3 * i, 4.2, accent[3])
        c.rect(4 + 3 * i, 2.6, 5.2 + 3 * i, 3.2, accent[4])
    return c.image()


def plain(size, accent, seed):
    g = Grid(size, seed)
    for x, y, xd, yd in g.each():
        v = (g.fbm(x, y, xd, yd) - 0.5) * 0.35 + 0.5
        col = accent[1 + min(3, int(v * 4))]
        g.img.putpixel((x, y), accent[4] if (yd < 2 and xd >= 1) or (xd < 2 and yd >= 1) else col)
    return g.img


def glass(size, accent, seed):
    g = Grid(size, seed)
    for x, y, xd, yd in g.each():
        if min(xd, yd, 16 - xd, 16 - yd) < 1:
            g.img.putpixel((x, y), accent[3])
        elif abs((xd + yd) % 7 - 0.5) < 0.4 and xd < 8:
            g.img.putpixel((x, y), accent[4])
    return g.img


def ore(size, key):
    img = plain(size, RAMPS["slate"], seed_of(key))
    r = RAMPS["quartz"], RAMPS["glow" if "charged" in key else "quartz"]
    k = 16 / size
    spots = ((4.5, 5.5), (9.5, 4.5), (7.5, 9.5), (11.5, 11.5), (3.5, 11.5))
    for y in range(size):
        for x in range(size):
            xd, yd = (x + 0.5) * k, (y + 0.5) * k
            for sx, sy in spots:
                d2 = (xd - sx) ** 2 + (yd - sy) ** 2
                if d2 < 1.3:
                    light = -((xd - sx) + (yd - sy))
                    img.putpixel((x, y), r[0][4 if "charged" in key and light > 0 else 3] if light > -0.2 else r[1][2])
    return img


def lit_panel(size, colors, level):
    """A light behind frosted glass in a thin dark frame: brightest in the middle, fading to the frame."""
    img, dim, bright = Image.new("RGBA", (size, size)), colors[1], colors[4]
    for y in range(size):
        for x in range(size):
            u, v = ((a * 16 // size if size == 16 else (a + 0.5) * 16 / size - 0.5) - 7.5 for a in (x, y))
            if max(abs(u), abs(v)) >= 7:
                img.putpixel((x, y), RAMPS["hull"][3 if v < -7 or u < -7 else 1])
                continue
            t = min(1.0, (1.08 - (u * u + v * v) ** 0.5 / 9.5) * (0.45 + 0.6 * level / 14))
            if size == 16:
                t = round(t * 6) / 6  # a few clean rings in the pixel pack
            img.putpixel((x, y), tuple(round(a + (b - a) * max(0.0, t)) for a, b in zip(dim, bright)))
    return img


def vault_tiles_native(size):
    tiles = {}
    accents = {d[3] for d in DEVICES + HIGH_DEVICES} | {t[3] for t in TIERS}
    for name in sorted(accents):
        tiles[f"vault_side_{name}"] = casing(size, "side", RAMPS[name]).image()
        tiles[f"vault_top_{name}"] = casing(size, "top").image()
    for key, _, _, accent, _ in DEVICES + HIGH_DEVICES:
        tiles[f"vault_{key}_front"] = front(size, key, RAMPS[accent])
    strips = {key: RAMPS[accent][3] for key, _, _, accent, _ in DEVICES + HIGH_DEVICES}
    tiles.update(ae_fronts(size, strips))  # terminals and drive bays: charcoal shell, lit cyan parts
    for key, _, _, accent, _ in TIERS:
        tiles[f"vault_{key}_side"] = tier_side(size, key, RAMPS[accent])
    for key, _, _ in ORES:
        tiles["vault_" + key] = ore(size, key)
    for stem, _, accent in FAMILIES:
        tiles["vault_" + stem] = plain(size, RAMPS[accent], seed_of(stem))
    for key, _, accent, light in PLAIN:
        tiles["vault_" + key] = lit_panel(size, RAMPS["glow" if "panel" in key else accent], light) if light else plain(size, RAMPS[accent], seed_of(key))
    for key, _, accent in GLASS:
        tiles["vault_" + key] = glass(size, RAMPS[accent], seed_of(key))
    return tiles
