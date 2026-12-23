"""Textures and block manifest entries for the vault network blocks.

Devices share the pale-metal casing of the machine blocks. The accent ramp says
which network a block belongs to (violet storage, cyan processing, green items,
blue fluids, amber power) and a small symmetric glyph on the display, derived
from the block name, tells blocks of one family apart."""
from pack_palette import RAMPS, TILE, h, new_tile, noise_tile
from vault_blocks_data import HIGH_DEVICES, DEVICES, DYED_LINES, FAMILIES, GLASS, LINES, ORES, PLAIN, SHAPED, TIERS

PEARL, HULL = RAMPS["pearl"], RAMPS["hull"]


def seed_of(name):
    return sum((i + 1) * ord(c) for i, c in enumerate(name)) % 9973


def shell(seed, kind, accent=None):
    img = noise_tile(PEARL[2:5], seed, contrast=0.16)
    for i in range(1, TILE - 1):
        img.putpixel((i, 1), PEARL[4])
        img.putpixel((1, i), PEARL[4])
        img.putpixel((i, TILE - 2), PEARL[1])
        img.putpixel((TILE - 2, i), PEARL[1])
    for i in range(TILE):
        for p in ((i, 0), (i, TILE - 1), (0, i), (TILE - 1, i)):
            img.putpixel(p, PEARL[0])
    if kind == "side":
        for x in range(3, TILE - 3):
            img.putpixel((x, 7), PEARL[1])
            img.putpixel((x, 8), PEARL[4])
    if kind == "top":
        for k in range(3, TILE - 3):
            img.putpixel((k, 3), PEARL[1])
            img.putpixel((3, k), PEARL[1])
    if accent:
        for x in range(3, TILE - 3):
            img.putpixel((x, TILE - 4), accent[3])
            img.putpixel((x, TILE - 3), accent[1])
    return img


def glyph(img, name, accent):
    """Display window with a left-right symmetric glyph: 4x3 cells of 2x2 pixels."""
    for y in range(3, 11):
        for x in range(3, 13):
            edge = x in (3, 12) or y in (3, 10)
            img.putpixel((x, y), HULL[1] if edge else accent[0])
    s = seed_of(name)
    cells = [[h(c, r, s) > 0.5 for c in range(2)] for r in range(3)]
    if not any(any(r) for r in cells):
        cells[1][0] = True
    for r in range(3):
        for c in range(4):
            if cells[r][c if c < 2 else 3 - c]:
                for dy in range(2):
                    for dx in range(2):
                        img.putpixel((4 + 2 * c + dx, 4 + 2 * r + dy), accent[4 if r < 2 else 3])
    for k, x in enumerate((4, 6, 8)):
        img.putpixel((x, 12), accent[4 - k % 2])


def accent_ramp(name):
    return RAMPS[name]


def faced(key, accent_name):
    a = accent_ramp(accent_name)
    front = shell(seed_of(key), "front", a)
    glyph(front, key, a)
    return front


def digit_mark(img, tier, accent):
    for i in range(tier):
        for y in range(4, 7):
            img.putpixel((4 + 3 * i, y), accent[4])
            img.putpixel((5 + 3 * i, y), accent[3])


def tier_of(key):
    return int(key.rsplit("_t", 1)[1]) if "_t" in key else 0


def line_tiles(key, accent_name):
    a = accent_ramp(accent_name)
    trunk = "trunk" in key
    lo, hi = (4, 12) if trunk else (5, 11)
    arm, core = new_tile(), new_tile()
    mid = (lo + hi) // 2
    for y in range(lo, hi):
        edge = y in (lo, hi - 1)
        for x in range(TILE):
            c = a[1] if edge else a[4] if y == lo + 1 else a[3] if y < mid else a[2]
            if trunk and mid - 1 <= y <= mid and x % 4 == 0:
                c = PEARL[4]
            arm.putpixel((x, y), c)
    for y in range(lo, hi):
        for x in range(lo, hi):
            edge = x in (lo, hi - 1) or y in (lo, hi - 1)
            core.putpixel((x, y), a[1] if edge else a[4] if (x, y) == (lo + 1, lo + 1) else a[3] if y < mid else a[2])
    return {f"{key}_arm": arm, f"{key}_core": core}


def plain_tile(accent_name, seed, kind="cube"):
    a = accent_ramp(accent_name)
    if kind == "glass":
        img = new_tile()
        for y in range(TILE):
            for x in range(TILE):
                edge = x in (0, TILE - 1) or y in (0, TILE - 1)
                if edge:
                    img.putpixel((x, y), a[3])
                elif (x + y) % 7 == 0 and x < 8:
                    img.putpixel((x, y), a[4])
        return img
    img = noise_tile(a[1:5], seed, contrast=0.35)
    for i in range(1, TILE - 1):
        img.putpixel((i, 1), a[4])
        img.putpixel((1, i), a[4])
    return img


def vault_tiles():
    """Every block texture of the vault blocks, by pack texture name."""
    tiles = {}
    accents = {d[3] for d in DEVICES + HIGH_DEVICES} | {t[3] for t in TIERS}
    for i, name in enumerate(sorted(accents)):
        tiles[f"vault_side_{name}"] = shell(500 + i, "side", accent_ramp(name))
        tiles[f"vault_top_{name}"] = shell(520 + i, "top")
    for key, _, look, accent, _ in DEVICES + HIGH_DEVICES:
        tiles[f"vault_{key}_front"] = faced(key, accent)
    for key, _, look, accent, _ in TIERS:
        side = shell(seed_of(key), "side", accent_ramp(accent))
        if "_t" in key:
            digit_mark(side, tier_of(key), accent_ramp(accent))
        tiles[f"vault_{key}_side"] = side
    for key, _, accent in LINES:
        tiles.update(line_tiles("vault_" + key, accent))
    for key, ramp in DYED_LINES:
        tiles.update(line_tiles("vault_" + key, ramp))
    for key, _, accent in ORES:
        img = plain_tile("slate", seed_of(key))
        for p in ((4, 5), (9, 4), (7, 9), (11, 11), (3, 11)):
            img.putpixel(p, RAMPS["quartz"][4 if "charged" in key else 3])
            img.putpixel((p[0] + 1, p[1]), RAMPS["glow" if "charged" in key else "quartz"][2])
        tiles["vault_" + key] = img
    for stem, _, accent in FAMILIES:
        tiles["vault_" + stem] = plain_tile(accent, seed_of(stem))
    for key, _, accent, _ in PLAIN:
        tiles["vault_" + key] = plain_tile(accent, seed_of(key))
    for key, _, accent in GLASS:
        tiles["vault_" + key] = plain_tile(accent, seed_of(key), "glass")
    return tiles


def vault_blocks():
    """blocks.json entries, keyed without the base: prefix."""
    b = {}
    for key, _, _, accent, _ in DEVICES + HIGH_DEVICES:
        b["vault_" + key] = {"model": "faces", "faces": {
            "front": f"vault_{key}_front", "side": f"vault_side_{accent}",
            "up": f"vault_top_{accent}", "down": f"vault_top_{accent}"}}
    for key, _, _, accent, _ in TIERS:
        b["vault_" + key] = {"model": "faces", "faces": {
            "side": f"vault_{key}_side", "up": f"vault_top_{accent}", "down": f"vault_top_{accent}"}}
    for key in [l[0] for l in LINES] + [d[0] for d in DYED_LINES]:
        b["vault_" + key] = {"model": "connector", "core": f"vault_{key}_core",
                             "arm": f"vault_{key}_arm", "radius_px": 4 if "trunk" in key else 3}
    cube = lambda n, **x: {"model": "faces", "faces": {"all": "vault_" + n}, **x}
    for key, _, _ in ORES:
        b["vault_" + key] = cube(key)
    for stem, _, _ in FAMILIES:
        for name in [stem] + [f"{stem}_{s}" for s, _ in SHAPED]:
            b["vault_" + name] = cube(stem)
    for key, _, _, level in PLAIN:
        light = {"light": {"level": level, "color": "#a8e4ff"}} if level else {}
        b["vault_" + key] = cube(key, **light)
    for key, _, _ in GLASS:
        b["vault_" + key] = cube(key, render="translucent", inside={"tint": "#dceff6"})
    return b
