"""Terrain, ore and wood tiles for sizes above 16 px. Same palettes, seeds and
features as `pack_terrain` (the 16 px originals stay the reference), but every
pixel is sampled from continuous noise in design units, so a 64 px tile has finer
grain, smoother strata and rounder pebbles instead of enlarged blocks.
Tiles stay seamless: all noise wraps at 16 design units."""
from PIL import Image

from pack_palette import RAMPS, TILE, h, pick, vnoise_f
from pack_decor import CLAY, ICE, VINE
from pack_terrain import ORES, WARM_SPECK


class Grid:
    """Visits every device pixel with its design-unit coordinates."""

    def __init__(self, size, seed, height=None):
        self.size, self.seed = size, seed
        self.k = TILE / size
        self.img = Image.new("RGBA", (size, height or size), (0, 0, 0, 0))

    def each(self):
        for y in range(self.img.height):
            for x in range(self.size):
                yield x, y, (x + 0.5) * self.k, (y + 0.5) * self.k

    def grain(self, x, y, salt=0):
        return h(x, y, self.seed + 2 + salt)

    def fbm(self, x, y, xd, yd, seed=None):
        """Coarse to fine value noise plus per-pixel grain, like `fbm` at 16 px."""
        s = self.seed if seed is None else seed
        return (0.42 * vnoise_f(xd, yd, s, 8) + 0.26 * vnoise_f(xd, yd, s + 1, 4)
                + 0.14 * vnoise_f(xd, yd, s + 7, 2) + 0.18 * h(x, y, s + 2))

    def cell(self, xd, yd, scale, salt):
        """White noise per cell of 1/scale design units, wrapping at the tile edge."""
        n = TILE * scale
        return h(int(xd * scale) % n, int(yd * scale) % n, self.seed + salt)


def _noise(size, colors, seed, bias=0.0, contrast=1.0):
    g = Grid(size, seed)
    for x, y, xd, yd in g.each():
        v = (g.fbm(x, y, xd, yd) - 0.5) * contrast + 0.5 + bias
        g.img.putpixel((x, y), pick(colors, v))
    return g


def stone(size, seed=11):
    g = _noise(size, RAMPS["slate"], seed, bias=-0.04, contrast=1.15)
    for x, y, xd, yd in g.each():
        if abs(((xd + 3 * yd + seed) % 11) - 0.5) < 0.32:  # faint diagonal strata hairline
            g.img.putpixel((x, y), pick(RAMPS["slate"], g.fbm(x, y, xd, yd) - 0.12))
        if g.cell(xd, yd, 2, 9) > 0.975:  # warm mineral speck in cool stone
            g.img.putpixel((x, y), WARM_SPECK)
    return g.img


def basalt(size):
    g = _noise(size, RAMPS["basalt"], 21, contrast=1.25)
    for x, y, xd, yd in g.each():
        wobble = (vnoise_f(xd, yd, 5, 4) - 0.5) * 1.2
        if (xd + wobble) % 8 < 0.55 and vnoise_f(xd, yd, 5, 4) > 0.25:  # columnar seams
            g.img.putpixel((x, y), RAMPS["basalt"][0])
    return g.img


def rubble(size):
    g = _noise(size, RAMPS["slate"], 31, bias=-0.08)
    for x, y, xd, yd in g.each():
        row = int(yd // 5)
        wob = (vnoise_f(xd, yd, 32, 4) - 0.5) * 0.7
        if (yd + wob) % 5 < 0.6 or ((xd + wob - 2 * row) % 5 < 0.6 and yd < 15):
            g.img.putpixel((x, y), RAMPS["slate"][0])
    return g.img


def dirt(size):
    g = _noise(size, RAMPS["soil"], 41, contrast=1.1)
    for x, y, xd, yd in g.each():
        if g.cell(xd, yd, 2, 3) > 0.94:  # embedded pebbles
            g.img.putpixel((x, y), RAMPS["slate"][2])
    return g.img


def grass_top(size):
    return _noise(size, RAMPS["gray_tint"], 51, bias=-0.1, contrast=1.2).img


def grass_side_overlay(size):
    g = Grid(size, 51)
    for x, y, xd, yd in g.each():
        depth = 3 + h(int(xd), 0, 53) * 4 + (h(x, 1, 55) - 0.5) * 1.4
        if yd < depth:
            v = g.fbm(x, y, xd, yd, 54) - 0.15 * (yd / depth)
            g.img.putpixel((x, y), pick(RAMPS["gray_tint"], v - 0.1))
    return g.img


def sand(size):
    return _noise(size, RAMPS["sand"], 61, bias=0.05, contrast=0.8).img


def gravel(size):
    g = _noise(size, RAMPS["slate"], 71, contrast=1.6)
    for x, y, xd, yd in g.each():
        cx, cy = int(xd // 2), int(yd // 2)
        if h(cx % 8, cy % 8, 73) > 0.55 and (xd - cx * 2 - 1) ** 2 + (yd - cy * 2 - 1) ** 2 < 1.3:  # round pebbles
            g.img.putpixel((x, y), pick(RAMPS["soil"], g.fbm(x, y, xd, yd, 74), 0))
    return g.img


def snow(size):
    return _noise(size, RAMPS["snow"], 81, bias=0.25, contrast=0.6).img


def log_side(size):
    g = Grid(size, 101)
    for x, y, xd, yd in g.each():
        stripe = 0.3 if (xd + (vnoise_f(xd, yd, 103, 4) - 0.5) * 0.8) % 4 < 1 else 0.0
        grain = vnoise_f(xd, (yd // 2) * 2, 101, 4) * 0.35 + stripe
        g.img.putpixel((x, y), pick(RAMPS["bark"], grain + h(x, y, 102) * 0.25))
    return g.img


def log_top(size):
    g = Grid(size, 111)
    for x, y, xd, yd in g.each():
        d = max(abs(xd - 8), abs(yd - 8)) + (vnoise_f(xd, yd, 112, 4) - 0.5) * 0.6
        ring = 0.5 + 0.35 * (1 if int(d) % 3 == 0 else -0.4) + h(x, y, 111) * 0.15
        g.img.putpixel((x, y), pick(RAMPS["bark"] if d > 6.5 else RAMPS["wood"], ring))
    return g.img


def planks(size):
    g = Grid(size, 121)
    for x, y, xd, yd in g.each():
        board = int(yd // 4)
        v = vnoise_f((xd + board * 5) % TILE, yd, 121, 8) * 0.5 + g.cell(xd, yd, 1, 1) * 0.2 + h(x, y, 123) * 0.15
        c = RAMPS["wood"][0] if yd % 4 >= 3 else pick(RAMPS["wood"], v)
        g.img.putpixel((x, y), c)
    return g.img


def leaves(size):
    """Gray cutout with transparent holes, tinted by the foliage color map."""
    g = Grid(size, 131)
    for x, y, xd, yd in g.each():
        if g.cell(xd, yd, 2, -2) > 0.22:
            g.img.putpixel((x, y), pick(RAMPS["gray_tint"], g.fbm(x, y, xd, yd, 132)))
    return g.img


def ore(size, name):
    ramp_name, seed, density = ORES[name]
    img = stone(size, 11)
    k = TILE / size
    spots = []
    for cy in range(2, TILE, 5):
        for cx in range(2, TILE, 5):
            if h(cx, cy, seed) < density + 0.2:
                spots.append((cx + int(h(cx, cy, seed + 3) * 3) + 1, cy + int(h(cx, cy, seed + 4) * 3) + 1))
    r = RAMPS[ramp_name]
    for y in range(size):
        for x in range(size):
            xd, yd = (x + 0.5) * k, (y + 0.5) * k
            for sx, sy in spots:
                dx, dy = (xd - sx + 8) % TILE - 8, (yd - sy + 8) % TILE - 8
                if dx * dx + dy * dy < 1.5:  # a rounded nugget lit from the top left
                    light = -(dx + dy) / 2
                    img.putpixel((x, y), r[3] if light > 0.35 else r[2] if light > -0.35 else r[1])
    return img


def cactus_side(size):
    g = Grid(size, 509)
    for x, y, xd, yd in g.each():
        rib = (xd % 4) / 4  # rounded ribs: shade follows a cosine across each rib
        shade = 1 if rib < 0.12 or rib > 0.9 else 3 if 0.38 < rib < 0.62 else 2
        g.img.putpixel((x, y), VINE[shade])
        if 0.22 < rib < 0.3 and g.cell(xd, yd, 1, 4) > 0.8 and yd % 2 < 0.6:
            g.img.putpixel((x, y), RAMPS["sand"][3])  # sparse spines
    return g.img


def cactus_top(size):
    g = _noise(size, VINE, 509, bias=-0.1)
    for x, y, xd, yd in g.each():
        if min(xd, yd, 16 - xd, 16 - yd) < 1:
            g.img.putpixel((x, y), VINE[1])
        elif any((xd - px) ** 2 + (yd - py) ** 2 < 0.5 for px, py in ((4.5, 4.5), (11.5, 4.5), (4.5, 11.5), (11.5, 11.5), (8, 8))):
            g.img.putpixel((x, y), RAMPS["sand"][4])
    return g.img


def clay(size):
    g = _noise(size, CLAY, 510, contrast=0.9)
    for x, y, xd, yd in g.each():
        if abs((xd + 2 * yd) % 9 - 0.5) < 0.3:  # fine wet-layer lines
            g.img.putpixel((x, y), pick(CLAY, g.fbm(x, y, xd, yd, 511) - 0.15))
    return g.img


def deep_stone(size):
    g = _noise(size, RAMPS["basalt"], 512, bias=-0.1, contrast=1.3)
    for x, y, xd, yd in g.each():
        if g.cell(xd, yd, 2, -1) > 0.985:
            g.img.putpixel((x, y), RAMPS["slate"][2])
        elif abs((xd * 2 + yd) % 13 - 0.5) < 0.3:
            g.img.putpixel((x, y), RAMPS["basalt"][0])
    return g.img


def ice(size):
    g = _noise(size, ICE, 514, bias=0.12, contrast=0.8)
    for x, y, xd, yd in g.each():
        r, gr, b, _ = g.img.getpixel((x, y))
        glint = abs(xd - yd - 1) < 0.35 and 3 < xd < 9 or abs(xd - yd + 3) < 0.35 and 10 < xd < 13
        g.img.putpixel((x, y), (234, 248, 255, 215) if glint else (r, gr, b, 185))  # translucent
    return g.img


def terrain_tiles_hd(size):
    tiles = {
        "stone": stone(size), "basalt": basalt(size), "rubble": rubble(size), "dirt": dirt(size),
        "grass_top": grass_top(size), "grass_side_overlay": grass_side_overlay(size),
        "sand": sand(size), "gravel": gravel(size), "snow": snow(size),
        "log_side": log_side(size), "log_top": log_top(size), "planks": planks(size),
        "leaves": leaves(size),
    }
    tiles.update({"cactus_side": cactus_side(size), "cactus_top": cactus_top(size), "clay": clay(size),
                  "deep_stone": deep_stone(size), "ice": ice(size)})
    for name in ORES:
        tiles["ore_" + name] = ore(size, name)
    return tiles
