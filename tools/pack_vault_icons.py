"""Item icons of the vault network: one silhouette per shape, drawn from the
accent ramp. Block items are small isometric cubes of the block's own tiles."""
from pack_iso import iso_cube
from pack_palette import RAMPS, TILE, h, new_tile
from pack_vault import seed_of
from vault_blocks_data import DEVICES, FAMILIES, GLASS, LINES, ORES, PLAIN, SHAPED, TIERS
from vault_items_data import ITEMS


def put(img, pts, c):
    for x, y in pts:
        if 0 <= x < TILE and 0 <= y < TILE:
            img.putpixel((x, y), c)


def fill(img, test, a, hi=4):
    for y in range(TILE):
        for x in range(TILE):
            if test(x, y):
                img.putpixel((x, y), a[hi] if y < 6 else a[3] if y < 9 else a[2] if y < 12 else a[1])


def crystal(a, k):
    img = new_tile()
    fill(img, lambda x, y: abs(x - 7.5) <= 4.5 - abs(y - 7.5) * 0.55 and 1 <= y <= 14, a)
    put(img, [(6, 4), (6, 5), (5, 6)], a[4])
    return img


def dust(a, k):
    img = new_tile()
    fill(img, lambda x, y: y >= 6 and abs(x - 7.5) <= (y - 5) * 0.8 and y <= 12, a)
    put(img, [(7, 5), (8, 5), (6, 6), (9, 6)], a[3])
    return img


def seed(a, k):
    img = new_tile()
    fill(img, lambda x, y: (x - 7.5) ** 2 / 9 + (y - 8) ** 2 / 20 < 1, a)
    put(img, [(7, 5), (7, 6)], RAMPS["vine"][4])
    return img


def plate(a, k):
    img = new_tile()
    fill(img, lambda x, y: 3 <= x <= 12 and 5 <= y <= 11, a)
    return img


def die(a, k):
    img = new_tile()
    fill(img, lambda x, y: 3 <= x <= 12 and 3 <= y <= 12, RAMPS["steel"])
    for r in range(3):
        for c in range(3):
            if h(c, r, k) > 0.45:
                put(img, [(5 + 2 * c, 5 + 2 * r), (6 + 2 * c, 5 + 2 * r)], a[4])
    return img


def board(a, k):
    img = new_tile()
    fill(img, lambda x, y: 2 <= x <= 13 and 3 <= y <= 12, RAMPS["vine"], 3)
    for x in range(4, 12):
        put(img, [(x, 6)], a[4])
        put(img, [(x, 9)], a[3])
    put(img, [(7, 7), (8, 8)], RAMPS["amber"][4])
    return img


def chip(a, k):
    img = new_tile()
    fill(img, lambda x, y: 4 <= x <= 11 and 4 <= y <= 11, RAMPS["hull"], 3)
    put(img, [(x, y) for x in range(6, 10) for y in range(6, 10)], a[3])
    put(img, [(7, 7), (8, 7)], a[4])
    for i in range(5, 11, 2):
        put(img, [(i, 3), (i, 12), (3, i), (12, i)], RAMPS["steel"][4])
    return img


def core(a, k):
    img = new_tile()
    fill(img, lambda x, y: (x - 7.5) ** 2 + (y - 7.5) ** 2 < 28, RAMPS["steel"], 3)
    fill(img, lambda x, y: (x - 7.5) ** 2 + (y - 7.5) ** 2 < 9, a)
    return img


def shell(a, k):
    img = new_tile()
    fill(img, lambda x, y: 3 <= x <= 12 and 2 <= y <= 13, RAMPS["pearl"], 3)
    put(img, [(x, 4) for x in range(5, 11)], a[4])
    put(img, [(x, 10) for x in range(5, 11)], a[2])
    return img


def antenna(a, k):
    img = new_tile()
    put(img, [(7, y) for y in range(6, 13)] + [(8, y) for y in range(6, 13)], RAMPS["steel"][3])
    for r in (2, 4, 6):
        put(img, [(7 + dx, 5 - dy) for dx in (-r // 2, r // 2 + 1) for dy in range(r // 2 + 1)], a[4])
    put(img, [(7, 4), (8, 4)], a[4])
    return img


def orb(a, k):
    img = new_tile()
    fill(img, lambda x, y: (x - 7.5) ** 2 + (y - 7.5) ** 2 < 25, a)
    put(img, [(5, 5), (6, 5), (5, 6)], RAMPS["pearl"][4])
    return img


def card(a, k):
    img = new_tile()
    fill(img, lambda x, y: 3 <= x <= 12 and 2 <= y <= 13, RAMPS["pearl"], 3)
    put(img, [(x, y) for x in range(5, 11) for y in range(4, 8)], a[3])
    put(img, [(x, 10) for x in range(5, 11)], a[2])
    return img


def tool(a, k):
    img = new_tile()
    for i in range(2, 13):
        put(img, [(i, 15 - i), (i + 1, 15 - i)], RAMPS["steel"][3 if i % 2 else 2])
    put(img, [(10, 3), (11, 3), (12, 4), (12, 5), (11, 4), (10, 4)], a[4])
    put(img, [(9, 4), (9, 5), (10, 5)], a[2])
    return img


def disk(a, k):
    img = new_tile()
    fill(img, lambda x, y: 3 <= x <= 12 and 2 <= y <= 13 and not (x >= 11 and y <= 3), RAMPS["pearl"], 3)
    put(img, [(x, y) for x in range(5, 11) for y in range(3, 6)], a[3])
    put(img, [(x, 11) for x in range(5, 11)], a[4])
    return img


def part(a, k):
    img = new_tile()
    fill(img, lambda x, y: 4 <= x <= 11 and 4 <= y <= 11, RAMPS["steel"], 3)
    put(img, [(x, y) for x in range(5, 11) for y in range(5, 11) if (x + y) % 2 == 0], a[4])
    return img


SHAPES = {s.__name__: s for s in (crystal, dust, seed, plate, die, board, chip, core, shell, antenna,
                                   orb, card, tool, disk, part)}


def vault_icons(tiles):
    icons = {}
    for key, _, _, shape, accent, _ in ITEMS:
        icons["vault_" + key] = SHAPES[shape](RAMPS[accent], seed_of(key))
    t = tiles

    def cube(top, left, right=None):
        return iso_cube(t[top], t[left], t[right or left])

    for key, _, look, accent, _ in DEVICES:
        icons["vault_" + key] = cube(f"vault_top_{accent}", f"vault_{key}_front", f"vault_side_{accent}")
    for key, _, _, accent, _ in TIERS:
        icons["vault_" + key] = cube(f"vault_top_{accent}", f"vault_{key}_side")
    for key, _, accent in LINES:
        icons["vault_" + key] = t[f"vault_{key}_arm"]
    for key, _, _ in ORES + GLASS + [(p[0], 0, 0) for p in PLAIN]:
        icons["vault_" + key] = cube("vault_" + key, "vault_" + key)
    for stem, _, _ in FAMILIES:
        for name in [stem] + [f"{stem}_{s}" for s, _ in SHAPED]:
            icons["vault_" + name] = cube("vault_" + stem, "vault_" + stem)
    return icons
