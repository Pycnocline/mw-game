"""Surface decoration blocks drawn on the 16 px tile: a cactus, clay, deep stone and ice.
Cross plants live in `pack_plants`, which draws them natively at any size."""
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
    return {"cactus_side": cactus_side(), "cactus_top": cactus_top(), "clay": clay(), "deep_stone": deep_stone(), "ice": ice()}
