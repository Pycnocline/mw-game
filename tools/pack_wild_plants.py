"""Flowers, wild plants, saplings and hives of the content shards, at any tile size.

Plants are cross sheets drawn with the shapes of `pack_plants`; hives are box models. Colors of trees and dyed flowers come
from the same tables as their leaves and dyes, so a species reads as one family."""
import math

from pack_groves import DYES, STRAW, TREES, shades
from pack_masonry import tile
from pack_palette import RAMPS, h, pick, ramp, upscale
from pack_plants import UNDER_PETALS, Cutout, blade, bloom, ellipse, fern, grass_tuft, snow_tuft, tuft

LEAF, VINE, FROST, BARK = RAMPS["herb"], RAMPS["vine"], RAMPS["frost"], RAMPS["bark"]
KELP = ramp("#12382e", "#1c5040", "#2a6c50", "#409064", "#6ab684")
BAMBOO = ramp("#3e5a1e", "#5c7e28", "#7ea236", "#a2c24e", "#cade7c")
MARSH = ramp("#2c3a20", "#43552c", "#5c723a", "#7a9250", "#a0b474")
HEATH = ramp("#4a2a4e", "#6e3e70", "#965a94", "#bc80b6", "#dea8d4")
STEAMY = ramp("#2a4a4a", "#3c6664", "#548480", "#74a69e", "#a2ccc0")
COMB = {"wild_hive": (STRAW, "#5a3a1a"), "wild_hive_marsh": (MARSH, "#20281a"), "wild_hive_deep": (RAMPS["basalt"], "#e08a2e"),
        "wild_hive_frost": (RAMPS["snow"], "#3a6a94"), "skep": (STRAW, "#3a2614")}

DYED_BLOOMS = {"flower_" + name: (shades(color), RAMPS["gold"][3], 1221 + i) for i, (name, color) in enumerate(DYES.items())
                if name not in ("red", "blue", "violet")}  # 这三色用野花贴图（pack_plants.py）


def bush(size, leaf, fruit=None, seed=0, trunk=0):
    """A round leafy bush; with `trunk` rows of stem it reads as a small tree."""
    c = Cutout(size)
    if trunk:
        c.poly([(7, 16), (7.4, 16 - trunk - 2), (8.8, 16 - trunk - 2), (9.2, 16)], BARK[3])
    base = 16 - trunk
    for i in range(26):
        x = 8 + (h(i, 0, seed) - 0.5) * 11
        y = base - 1.5 - h(i, 1, seed) * (9.5 if not trunk else 8)
        reach = 1 - abs(x - 8) / 9
        y = max(y, base - 2 - 9 * reach)
        lit = 1 + int((base - y) / 3.2) + (1 if h(i, 2, seed) > 0.7 else 0)
        ellipse(c, x, y, 2.1, 1.7, leaf[min(4, lit)], h(i, 3, seed) * 3)
    for i in range(6 if fruit else 0):
        x, y = 8 + (h(i, 4, seed) - 0.5) * 9, base - 3 - h(i, 5, seed) * 6
        ellipse(c, x, y, 1.15, 1.15, fruit[0])
        ellipse(c, x - 0.3, y - 0.3, 0.6, 0.6, fruit[1])
    return c.image()


def stalks(size, colors, seed, joints=0):
    """Tall canes; `joints` draws the dark rings of bamboo and cane."""
    c = Cutout(size)
    for i, x in enumerate((3.2, 6.6, 9.8, 13)):
        top = h(i, 0, seed) * 4
        c.poly([(x - 0.8, 16), (x - 0.7, top), (x + 0.7, top), (x + 0.8, 16)], colors[2])
        c.poly([(x - 0.8, 16), (x - 0.7, top), (x - 0.1, top), (x - 0.1, 16)], colors[3])
        for j in range(joints):
            y = top + 2 + j * 4
            c.poly([(x - 0.9, y), (x + 0.9, y), (x + 0.9, y + 0.8), (x - 0.9, y + 0.8)], colors[1])
        blade(c, x, top + 1, colors[2:] + colors[:2], 2.4 if i % 2 else -2.4, 1.1, top + 5)
    return c.image()


def vine(size, leaf, fruit):
    """A climbing vine with hanging bunches."""
    c = Cutout(size)
    for x in (4, 11):
        for y in range(0, 15, 3):
            ellipse(c, x + (y % 2) * 2 - 1, y + 1.5, 2.2, 1.6, leaf[2 + y % 3], y * 0.5)
    for cx, cy in ((7, 6), (12, 10), (4, 10)):
        for row, n in ((0, 3), (1, 2), (2, 1)):
            for i in range(n):
                ellipse(c, cx + (i - (n - 1) / 2) * 1.6, cy + row * 1.4, 0.95, 0.95, fruit[(i + row) % 2])
    return c.image()


def cattails(size):
    c = Cutout(size)
    tuft(c, (4, 7.5, 11, 13), (5, 3, 4, 7), MARSH, 1.4, 1201, 1.4)
    for x, y in ((5.5, 1), (10, 2.5)):
        c.poly([(x - 0.3, 16), (x - 0.3, y), (x + 0.4, y), (x + 0.4, 16)], MARSH[3])
        ellipse(c, x, y + 3, 1.1, 2.4, BARK[3])
    return c.image()


def ribbon(size, colors, seed):
    """Wavy water weed."""
    c = Cutout(size)
    for i, x in enumerate((2.5, 8, 13)):
        top = 1 + h(i, 0, seed) * 5
        for k in range(int((16 - top) * 2)):
            y = 16 - k / 2
            sway = math.sin(k / 3.2 + i * 2) * 1.1
            ellipse(c, x + sway, y, 0.95, 0.7, colors[2 + (k // 4 + i) % 3])
    return c.image()


def mixed(size, leaf, dots, seed):
    """Short herbs with small colored heads."""
    c = Cutout(size)
    tuft(c, (3, 5.5, 8, 10.5, 13), (9, 7, 8, 6.5, 9), leaf, 1.3, seed, 1.7)
    for i, (x, y) in enumerate(((3.5, 8), (6, 5.5), (9, 6.5), (11.5, 5), (13, 8.5))):
        ellipse(c, x, y, 1.25, 1.25, dots[i % len(dots)])
    return c.image()


def mushrooms(size):
    c = Cutout(size)
    for x, top, w, cap in ((5, 7, 3, RAMPS["crystal"]), (10.5, 5, 3.6, RAMPS["copper"]), (13, 11, 2, RAMPS["sand"])):
        c.poly([(x - 0.7, 16), (x - 0.5, top + 1), (x + 0.5, top + 1), (x + 0.7, 16)], RAMPS["snow"][2])
        ellipse(c, x, top + 1, w, 1.9, cap[2])
        ellipse(c, x - w * 0.3, top + 0.4, w * 0.5, 0.9, cap[4])
    return c.image()


def cactus_clump(size):
    c = Cutout(size)
    for cx, cy, rx, ry in ((8, 9.5, 2.4, 6.5), (4, 9, 1.4, 3), (12, 8, 1.4, 3.4)):
        ellipse(c, cx, cy, rx, ry, VINE[1])
        ellipse(c, cx - rx * 0.25, cy, rx * 0.55, ry * 0.9, VINE[3])
    c.poly([(4, 11), (8, 11), (8, 12.6), (4, 12.6)], VINE[2])
    c.poly([(8, 10), (12, 10), (12, 11.6), (8, 11.6)], VINE[2])
    ellipse(c, 8, 2.8, 1.4, 1, RAMPS["crystal"][4])
    return c.image()


def comb(colors, hole):
    """Coiled hive wall; the front also has the entrance."""
    def wall(x, y):
        return pick(colors, (0.75, 0.6, 0.45, 0.15)[y % 4] + (h((x + y // 4 * 3) // 3, y // 4, 1213) - 0.5) * 0.24)
    dark = ramp(hole)[0]
    return tile(wall), tile(lambda x, y: dark if (x - 7.5) ** 2 + (y - 9.5) ** 2 < 7 else wall(x, y))


def _crosses(size):
    fruit = {n: ramp(*f) if f else None for n, (_, f, _) in TREES.items()}
    leaf = {n: spec[0] for n, spec in TREES.items()}
    gold, white = RAMPS["gold"], RAMPS["snow"]
    t = {name: bloom(size, *look, UNDER_PETALS) for name, look in DYED_BLOOMS.items()}
    t.update({
        "flora_cattail": cattails(size), "flora_kelp": ribbon(size, KELP, 1231), "flora_water_weed": ribbon(size, VINE, 1233),
        "flora_meadow": mixed(size, LEAF, (gold[3], white[4], RAMPS["crystal"][3]), 1235), "flora_heath": mixed(size, LEAF, HEATH[2:], 1237),
        "flora_marsh": grass_tuft(size, MARSH, 1239), "flora_dune": grass_tuft(size, STRAW, 1241), "flora_frost": snow_tuft(size),
        "flora_steam": fern(size, STEAMY),
        "wild_bamboo_grove": stalks(size, BAMBOO, 1243, 4), "wild_cane_patch": stalks(size, LEAF, 1245, 3),
        "wild_berry_bush": bush(size, LEAF, ramp("#8c1f3c", "#ec5a68"), 1247), "wild_fiber_grass": grass_tuft(size, STRAW, 1249),
        "wild_garden": mixed(size, VINE, (RAMPS["amber"][3], RAMPS["crystal"][2], LEAF[4]), 1251),
        "wild_herb_patch": mixed(size, VINE, (RAMPS["violet"][3], white[4]), 1253), "wild_mushroom_patch": mushrooms(size),
        "wild_grape_vine": vine(size, LEAF, (RAMPS["violet"][1], RAMPS["violet"][2])), "wild_cactus": cactus_clump(size),
        "wild_fruit": bush(size, leaf["fruit"], fruit["fruit"], 1255),
        "wild_fruit_tree": bush(size, leaf["fruit"], fruit["fruit"], 1257, 5), "wild_citrus_tree": bush(size, leaf["citrus"], fruit["citrus"], 1259, 5),
        "wild_nut_tree": bush(size, leaf["nut"], fruit["nut"], 1261, 5), "wild_maple": bush(size, leaf["maple"], None, 1263, 5),
        "wild_giant_tree": bush(size, leaf["giant"], None, 1265, 6),
    })
    return t


def wild_tiles(size):
    out = _crosses(size)
    for name, (colors, hole) in COMB.items():
        out[name + "_side"], out[name + "_front"] = (upscale(img, size // 16) for img in comb(colors, hole))
    return out


def wild_blocks():
    b = {name: {"model": "cross", "render": "cutout", "texture": name} for name in _crosses(16)}
    for name in COMB:
        side = name + "_side"
        b[name] = {"feature": "factory", "model": "faces", "faces": {"front": name + "_front", "side": side, "up": side, "down": side},
                   "parts": {"boxes": [{"from": [1, 0, 1], "to": [15, 13, 15], "faces": {"all": side, "front": name + "_front"}},
                                       {"from": [3, 13, 3], "to": [13, 16, 13], "faces": {"all": side}}]}}
    return b
