"""Surface decoration blocks drawn on the 16 px tile: a cactus, clay, deep stone and ice.
Cross plants live in `pack_plants`, which draws them natively at any size."""
import math

from PIL import Image, ImageDraw

from pack_palette import RAMPS, TILE, fbm, h, new_tile, noise_tile, pick

LEAF, VINE, FROST = RAMPS["leaf"], RAMPS["vine"], RAMPS["frost"]
EMBER = ["#4a1418", "#8a2a28", "#c8483c", "#f07a5a", "#ffc8a8"]
CLAY = ["#463e4c", "#645a68", "#82788a", "#a096a8", "#c4bace"]


def _c(code):
    code = code.lstrip("#")
    return tuple(int(code[i:i + 2], 16) for i in (0, 2, 4)) + (255,)


EMBER = [_c(c) for c in EMBER]
CLAY = [_c(c) for c in CLAY]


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
    """Clear ice: an even pale body, soft frost patches and a few long bright cracks. No single-pixel noise."""
    return clear_ice(TILE, 1)


# Cracks as open polylines in 16 px design units; they leave one edge where they enter the opposite one.
ICE_CRACKS = (((0, 5), (3, 6), (6, 9), (10, 10), (13, 8), (16, 5)), ((6, 9), (7, 5), (9, 2), (9, 0)), ((9, 16), (11, 13), (10, 10)))
# Body, frost, crack, then how little of the face the frost takes and how solid the body is: sea ice is packed and white, old ice deep blue and clean.
ICES = {"ice": ((168, 208, 232), (206, 230, 243), (236, 248, 255), 0.7, 118),
        "pack_ice": ((214, 230, 240), (232, 242, 248), (150, 190, 218), -0.5, 200),
        "blue_ice": ((84, 150, 222), (124, 180, 236), (196, 226, 252), 1.0, 160)}


def clear_ice(size, scale, kind="ice"):
    body, rime, crack, bare, solid = ICES[kind]
    img = Image.new("RGBA", (size, size))
    px = img.load()
    unit = TILE / size
    for y in range(size):
        for x in range(size):
            u, v = (x + 0.5) * unit, (y + 0.5) * unit
            # Two low waves that repeat with the tile.
            wave = math.sin(math.tau * (u + 2 * v) / TILE) + math.sin(math.tau * (2 * u - v) / TILE + 1.3)
            share = min(max((wave - bare) / 1.1, 0), 1)
            share = round(share * 3) / 3
            color = [round(a + (b - a) * share) for a, b in zip(body, rime)]
            px[x, y] = (*color, round(solid + 34 * share))
    draw = ImageDraw.Draw(img)
    for line in ICE_CRACKS:
        draw.line([(min(x / unit, size - 1), min(y / unit, size - 1)) for x, y in line], fill=(*crack, min(solid + 50, 255) if solid > 118 else 168), width=scale)
    return img


def decor_tiles():
    return {"cactus_side": cactus_side(), "cactus_top": cactus_top(), "clay": clay(), "deep_stone": deep_stone(), "ice": ice(),
            **{kind: clear_ice(TILE, 1, kind) for kind in ICES if kind != "ice"}}
