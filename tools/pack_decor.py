"""Surface decoration: cross plants, mushrooms, a cactus block, clay, deep stone and ice.

Plants are drawn on the 16-px tile with hand-placed pixels from a seeded hash, so the
output is deterministic. Each plant function returns a tile; `decor_tiles()` maps
texture names to tiles. Names match the blocks listed in `docs/design/art/resource-pack-format.md`."""
from pack_palette import RAMPS, TILE, fbm, h, new_tile, noise_tile, pick

LEAF, VINE, FROST = RAMPS["leaf"], RAMPS["vine"], RAMPS["frost"]
EMBER = ["#4a1418", "#8a2a28", "#c8483c", "#f07a5a", "#ffc8a8"]
CLAY = ["#463e4c", "#645a68", "#82788a", "#a096a8", "#c4bace"]
ICE = ["#5a88b8", "#78a8d0", "#9ccae4", "#c4e4f2", "#eaf8ff"]


def _c(code):
    code = code.lstrip("#")
    return tuple(int(code[i:i + 2], 16) for i in (0, 2, 4)) + (255,)


EMBER = [_c(c) for c in EMBER]
CLAY = [_c(c) for c in CLAY]
ICE = [_c(c) for c in ICE]


def _blades(xs, heights, ramp, seed, lean=0):
    """Tapering grass blades from the tile bottom; `lean` bends tips sideways."""
    img = new_tile()
    for i, (x, top) in enumerate(zip(xs, heights)):
        for y in range(15, top - 1, -1):
            t = (15 - y) / max(1, 15 - top)
            dx = int(lean * t * t * (1 if i % 2 else -1))
            px = x + dx
            if 0 <= px < TILE:
                img.putpixel((px, y), ramp[min(4, 1 + int(t * 3) + (h(px, y, seed) > 0.8))])
    return img


def _stem(img, x, top, ramp):
    for y in range(top, 16):
        img.putpixel((x, y), ramp[2 if y % 3 else 1])
        if y > 10 and y % 2:
            img.putpixel((x + (1 if y % 4 == 1 else -1), y), ramp[3])


def _flower(petals, center, cx=8, top=4, extra=()):
    img = new_tile()
    _stem(img, cx, top + 3, LEAF)
    for dx, dy in ((-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1)):
        img.putpixel((cx + dx, top + 1 + dy), petals[3])
    for dx, dy in ((-2, 1), (2, 1), (0, -2), (-2, -1), (2, -1)):
        if (dx, dy) in extra or not extra:
            img.putpixel((cx + dx, top + 1 + dy), petals[2])
    img.putpixel((cx, top + 1), center)
    return img


def tall_grass():
    return _blades([2, 4, 6, 8, 10, 12, 14], [3, 7, 2, 6, 4, 8, 5], LEAF, 501, 2)


def grass_tuft():
    return _blades([4, 6, 8, 10, 12], [9, 11, 8, 10, 12], LEAF, 502, 1)


def bloom(petals, center, seed):
    img = _blades([3, 12], [11, 12], LEAF, seed, 1)
    img.alpha_composite(_flower(petals, center, 8, 3 + seed % 3))
    return img


def fern():
    img = new_tile()
    for side in (-1, 1):
        for k in range(1, 7):
            x, y = 8 + side * k, 15 - k - (k * k) // 8
            if 0 <= x < TILE and y >= 2:
                img.putpixel((x, y), LEAF[3 if k < 5 else 4])
                if k % 2 == 0 and y + 1 < TILE:
                    img.putpixel((x, y + 1), LEAF[1])
    for y in range(4, 16):
        img.putpixel((8, y), LEAF[2])
    return img


def _shroom(cap, stem, cx, top, w):
    img = new_tile()
    for y in range(top, 15):
        img.putpixel((cx, y), stem[3 if y % 2 else 2])
    for dy in range(3):
        half = w - dy if dy else w - 1
        for x in range(cx - half, cx + half + 1):
            img.putpixel((x, top - dy + 1), cap[2 + (x < cx) if dy < 2 else 4])
    for x in range(cx - w + 1, cx + w, 2):
        img.putpixel((x, top), cap[4])
    return img


def shroom(cap, stem, seed):
    img = new_tile()
    img.alpha_composite(_shroom(cap, stem, 5, 10, 3))
    img.alpha_composite(_shroom(cap, stem, 11, 8, 4))
    return img


def needle_shrub():
    img = new_tile()
    for y in range(4, 16):
        half = 1 + (y - 4) // 3
        for x in range(8 - half, 9 + half):
            img.putpixel((x, y), pick(RAMPS["leaf"], 0.15 + fbm(x, y, 503) * 0.55 - (x - 8) * 0.04))
    return img


def pine_sprout():
    img = new_tile()
    for y in range(8, 16):
        img.putpixel((8, y), RAMPS["bark"][2])
    for k, y in enumerate(range(6, 12, 2)):
        for x in range(8 - k - 1, 8 + k + 2):
            img.putpixel((x, y), LEAF[1 + (x > 8) + (k == 0)])
    return img


def snow_tuft():
    img = _blades([4, 7, 10, 12], [10, 8, 11, 9], FROST, 504, 1)
    for x, y in ((3, 9), (8, 7), (11, 10), (6, 11)):
        img.putpixel((x, y), RAMPS["snow"][4])
    return img


def ice_bloom():
    img = new_tile()
    for x, top in ((4, 8), (8, 4), (12, 9)):
        for y in range(top, 16):
            img.putpixel((x, y), ICE[1 + (y - top) // 4 if y - top < 8 else 1])
            if y - top < 5:
                img.putpixel((x + 1, y), ICE[0])
        img.putpixel((x, top), ICE[4])
    return img


def reed():
    img = new_tile()
    for x, top in ((3, 2), (6, 0), (9, 3), (12, 1)):
        for y in range(top, 16):
            img.putpixel((x, y), LEAF[2 + (y % 5 == 0)])
        for k in range(1, 4):
            img.putpixel((x + (1 if x % 2 else -1), top + 3 + 2 * k), LEAF[3])
    return img


def cattail():
    img = new_tile()
    for x, top in ((4, 3), (10, 1)):
        for y in range(top + 4, 16):
            img.putpixel((x, y), LEAF[2])
        for y in range(top, top + 5):
            img.putpixel((x, y), RAMPS["bark"][2 + (y % 2)])
            img.putpixel((x + 1, y), RAMPS["bark"][1])
        img.putpixel((x, top - 1), RAMPS["bark"][4])
    for y in range(10, 16):
        img.putpixel((7, y), LEAF[3])
    return img


def spore_bulb(rampname="teal"):
    img = new_tile()
    r = RAMPS[rampname]
    for y in range(10, 16):
        img.putpixel((8, y), VINE[2])
    for dx, dy in ((0, 0), (-1, 1), (1, 1), (-2, 2), (2, 2), (-1, 3), (0, 3), (1, 3), (0, 2), (-1, 2), (1, 2)):
        img.putpixel((8 + dx, 5 + dy), r[3 if dy < 2 else 2])
    img.putpixel((8, 6), r[4])
    return img


def glow_fern():
    img = fern()
    px = img.load()
    for y in range(TILE):
        for x in range(TILE):
            if px[x, y][3]:
                px[x, y] = RAMPS["teal"][min(4, 1 + [LEAF[1], LEAF[2], LEAF[3], LEAF[4]].index(px[x, y]) if px[x, y] in LEAF[1:5] else 2)]
    return img


def dry_bush(seed=505):
    img = new_tile()
    for k in range(10):
        x, y = 8, 15
        for _ in range(5 + k % 3):
            x += (-1 if k % 2 else 1) * (1 if h(k, _, seed) > 0.4 else 0)
            y -= 1
            if 0 <= x < TILE:
                img.putpixel((x, y), RAMPS["wood"][1 + (y % 3)])
    return img


def thorn_shrub():
    img = dry_bush(506)
    px = img.load()
    for y in range(TILE):
        for x in range(TILE):
            if px[x, y][3] and h(x, y, 507) > 0.82:
                px[x, y] = RAMPS["sand"][4]
    return img


def dry_tuft():
    return _blades([4, 6, 8, 10, 12], [10, 9, 11, 8, 10], RAMPS["sand"], 508, 1)


def cactus_flower():
    img = new_tile()
    for dx in (-1, 0, 1):
        img.putpixel((8 + dx, 12), EMBER[3])
    for dx, dy in ((0, 11), (-2, 12), (2, 12), (0, 13)):
        img.putpixel((8 + dx, dy), EMBER[2])
    img.putpixel((8, 12), RAMPS["amber"][4])
    return img


def cactus_side():
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            rib = x % 4
            img.putpixel((x, y), VINE[1] if rib == 0 else VINE[3] if rib == 2 else VINE[2])
            if x % 4 == 1 and y % 6 == (x // 4) % 3 * 2:
                img.putpixel((x, y), RAMPS["sand"][3])  # sparse spines
    return img


def cactus_top():
    img = noise_tile(VINE, 509, bias=-0.1)
    for i in range(TILE):
        for p in ((i, 0), (i, 15), (0, i), (15, i)):
            img.putpixel(p, VINE[1])
    for x, y in ((4, 4), (11, 4), (4, 11), (11, 11), (8, 8)):
        img.putpixel((x, y), RAMPS["sand"][4])
    return img


def clay():
    img = noise_tile(CLAY, 510, bias=0.0, contrast=0.9)
    for y in range(TILE):
        for x in range(TILE):
            if (x + 2 * y) % 9 == 0:  # fine wet-layer lines
                img.putpixel((x, y), pick(CLAY, fbm(x, y, 511) - 0.15))
    return img


def deep_stone():
    img = noise_tile(RAMPS["basalt"], 512, bias=-0.1, contrast=1.3)
    for y in range(TILE):
        for x in range(TILE):
            if h(x, y, 513) > 0.985:
                img.putpixel((x, y), RAMPS["slate"][2])
            elif (x * 2 + y) % 13 == 0:
                img.putpixel((x, y), RAMPS["basalt"][0])
    return img


def ice():
    img = noise_tile(ICE, 514, bias=0.12, contrast=0.8)
    px = img.load()
    for y in range(TILE):
        for x in range(TILE):
            r, g, b, _ = px[x, y]
            px[x, y] = (r, g, b, 185)  # translucent
    for k in range(3, 9):
        px[k, k - 1] = (234, 248, 255, 215)
    for k in range(10, 13):
        px[k, k + 1 - 4] = (234, 248, 255, 215)
    return img


def decor_tiles():
    gold, blue, white = RAMPS["amber"], RAMPS["water"], RAMPS["snow"]
    violet = RAMPS["violet"]
    return {
        "tall_grass": tall_grass(), "grass_tuft": grass_tuft(),
        "bloom_gold": bloom(gold, gold[4], 520), "bloom_blue": bloom(blue, white[4], 521),
        "bloom_white": bloom(white, gold[3], 522), "bloom_violet": bloom(violet, gold[4], 523),
        "fern": fern(), "shroom_brown": shroom(RAMPS["wood"], RAMPS["sand"], 524),
        "shroom_red": shroom(EMBER, RAMPS["sand"], 525), "shroom_pale": shroom(RAMPS["quartz"], RAMPS["sand"], 526),
        "needle_shrub": needle_shrub(), "pine_sprout": pine_sprout(),
        "snow_tuft": snow_tuft(), "ice_bloom": ice_bloom(),
        "reed": reed(), "cattail": cattail(), "bog_flower": bloom(RAMPS["violet"], white[4], 527),
        "glow_fern": glow_fern(), "spore_bulb": spore_bulb(),
        "dry_bush": dry_bush(), "thorn_shrub": thorn_shrub(), "dry_tuft": dry_tuft(),
        "cactus_flower": cactus_flower(), "cactus_side": cactus_side(), "cactus_top": cactus_top(),
        "clay": clay(), "deep_stone": deep_stone(), "ice": ice(),
    }
