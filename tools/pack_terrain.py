"""Procedural terrain, ore and wood tiles. Every pixel comes from the shared
noise and the palette ramps; nothing is traced from any other artwork."""
import math

from PIL import Image

from pack_palette import RAMPS, TILE, blend, centered, even_wood, fbm, h, leaning, new_tile, noise_tile, pick, vnoise, vnoise_f

WARM_SPECK = (176, 138, 102, 255)
PEBBLE = (127, 114, 118, 255)


def _tile(color):
    """A tile from `color(x, y)`; `None` leaves the pixel clear."""
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            c = color(x, y)
            if c:
                img.putpixel((x, y), c)
    return img


def stone(seed=11):
    """Mottled slate with faint slanted cracks."""
    def color(x, y):
        v = 0.5 + centered(vnoise(x, y, seed, 2), 0.6) + centered(vnoise(x, y, seed + 2, 4), 0.3) + centered(h(x, y, seed + 1), 0.22)
        if (x + 2 * y + int(vnoise(x, y, seed + 3, 4) * 5)) % 16 == 0:
            v -= 0.22
        return pick(RAMPS["slate"], 0.16 + v * 0.72)
    return _tile(color)


def basalt():
    img = noise_tile(RAMPS["basalt"], 21, contrast=1.25)
    for y in range(TILE):
        for x in range(TILE):
            if x % 8 == 0 and vnoise(x, y, 5, 4) > 0.25:  # vertical columnar seams
                img.putpixel((x, y), RAMPS["basalt"][0])
    return img


def rubble():
    img = noise_tile(RAMPS["slate"], 31, bias=-0.08)
    for gy in range(0, TILE, 5):
        for gx in range(0, TILE, 5):
            ox = (gx + (gy // 5) * 2) % TILE
            for k in range(5):
                img.putpixel(((ox + k) % TILE, gy % TILE), RAMPS["slate"][0])
                img.putpixel((ox % TILE, (gy + k) % TILE), RAMPS["slate"][0])
    return img


def dirt():
    def color(x, y):
        if h(x, y, 31) > 0.982:
            return PEBBLE
        v = 0.5 + centered(vnoise(x, y, 21, 2), 0.75) + centered(h(x, y, 22), 0.3)
        return pick(RAMPS["soil"], 0.22 + 0.6 * v)
    return _tile(color)


def _turf(x, y):
    v = 0.5 + centered(vnoise(x, y, 5, 2), 0.55) + centered(h(x, y, 6), 0.42)
    return leaning(pick(RAMPS["gray_tint"], 0.12 + v * 0.8), vnoise(x, y, 7, 4))


def grass_top():
    """Neutral gray: tinted at runtime by the grass color map."""
    return _tile(_turf)


def grass_side_overlay():
    """The turf hanging over the soil; its upper rows match the top face."""
    return _tile(lambda x, y: _turf(x, y) if y < 3 + int(h(x, 1, 9) * 3.2) else None)


def sand():
    return noise_tile(RAMPS["sand"], 61, bias=0.05, contrast=0.8)


def gravel():
    img = noise_tile(RAMPS["slate"], 71, contrast=1.6)
    for y in range(TILE):
        for x in range(TILE):
            if h(x // 2, y // 2, 73) > 0.55:
                img.putpixel((x, y), pick(RAMPS["soil"], fbm(x, y, 74), 0))
    return img


def snow():
    return noise_tile(RAMPS["snow"], 81, bias=0.25, contrast=0.6)


def water_frames(frames=4, size=TILE):
    """Water strip; sampled finer above 16 px, so the ripples stay the same shape."""
    img = new_tile(size * frames) if size == TILE else Image.new("RGBA", (size, size * frames), (0, 0, 0, 0))
    k = TILE / size
    for f in range(frames):
        for y in range(size):
            for x in range(size):
                xd, yd = (x + 0.5) * k - 0.5, (y + 0.5) * k - 0.5
                wave = vnoise_f((xd + 4 * f) % TILE, yd, 91, 8)
                ripple = vnoise_f(xd, (yd + 4 * f) % TILE, 92, 4)
                r, g, b, _ = pick(RAMPS["water"], 0.6 * wave + 0.4 * ripple)
                # Real transparency so the translucent pass can blend: brighter ripples are a little more opaque.
                img.putpixel((x, f * size + y), (r, g, b, 150 + int(30 * ripple)))
    return img


BARK_RIBS = (0.55, 0.75, 0.6, 0.12, 0.5, 0.7, 0.62, 0.2)  # brightness across one rib pair


def bark(colors, seed):
    """Upright ribs with soft grooves; some ribs shift sideways so they do not run ruler-straight."""
    colors = even_wood(colors)

    def color(x, y):
        rib = BARK_RIBS[(x + (1 if vnoise(x, y, seed + 1, 4) > 0.6 else 0)) % 8]
        return blend(colors, 0.3 + rib * 0.6 + centered(h(x, y // 5, seed), 0.14))
    return _tile(color)


def cut_end(rind, colors, seed):
    """Sawn end: rounded growth rings inside a ring of bark."""
    rind = even_wood(rind)

    def color(x, y):
        square = max(abs(x - 7.5), abs(y - 7.5))
        if square > 6.6:
            return pick(rind, 0.5 + centered(h(x, y, seed), 0.5))
        ring = int(math.hypot(x - 7.5, y - 7.5) * 0.6 + square * 0.4)
        return pick(colors, (0.72 if ring % 2 == 0 else 0.5) + centered(h(x, y, seed + 1), 0.14))
    return _tile(color)


def log_side():
    return bark(RAMPS["bark"], 51)


def log_top():
    return cut_end(RAMPS["bark"], RAMPS["wood"], 55)


def plank_color(colors, x, y, seed):
    """Four long boards per tile with fine seams and faint grain. Only one board has a butt joint: with
    one in each, a wall or roof looked like courses of short bricks."""
    colors = even_wood(colors)
    row = y // 4
    if y % 4 == 3 or (row == 1 and x == int(h(row, 0, seed) * TILE)):
        return blend(colors, 0.2)
    v = 0.52 + centered(h(row, 2, seed), 0.12) + (0.06 if y % 4 == 0 else 0)
    return blend(colors, v + centered(h((x + row * 5) % TILE // 8, y, seed + 1), 0.12))


def boards(colors, seed):
    return _tile(lambda x, y: plank_color(colors, x, y, seed))


def planks():
    return boards(RAMPS["wood"], 61)


def leaf_tile(colors, seed, gap=0.27, shift=0.0):
    """Cutout foliage: clear gaps between leaves two to three pixels wide."""
    def color(x, y):
        if vnoise(x, y, seed, 2) * 0.6 + h(x, y, seed + 1) * 0.4 < gap:
            return None
        leaf = 0.5 + centered(h(x // 2 + y // 2, y // 2, seed + 2), 0.6) + centered(h(x, y, seed + 3), 0.35)
        return pick(colors, 0.1 + 0.85 * leaf + shift)
    return _tile(color)


def leaves():
    """Gray cutout with transparent holes, tinted by the foliage color map."""
    return leaf_tile(RAMPS["gray_tint"], 71)


ORES = {
    "coal": ("coal", 141, 0.42),
    "copper": ("copper", 151, 0.40),
    "tin": ("tin", 161, 0.40),
    "iron": ("iron", 171, 0.40),
    "lead": ("lead", 181, 0.40),
    "gold": ("gold", 191, 0.36),
    "zinc": ("zinc", 201, 0.40),
    "nickel": ("nickel", 211, 0.40),
    "sulfur": ("sulfur", 221, 0.44),
    "quartz": ("quartz", 231, 0.36),
}


def ore(name):
    ramp_name, seed, density = ORES[name]
    img = stone(seed=11)
    for cy in range(2, TILE, 5):
        for cx in range(2, TILE, 5):
            if h(cx, cy, seed) < density + 0.2:
                ox = int(h(cx, cy, seed + 3) * 3)
                oy = int(h(cx, cy, seed + 4) * 3)
                for dy in range(2):
                    for dx in range(2):
                        px, py = (cx + ox + dx) % TILE, (cy + oy + dy) % TILE
                        shade = 3 if (dx, dy) == (0, 0) else 2 if dx + dy == 1 else 1
                        img.putpixel((px, py), RAMPS[ramp_name][shade])
    return img


def storage(ramp_name, seed, lift=0):
    """Storage block: a framed plate in the material's ramp. Bare metal takes `lift` 1, a tone lighter:
    under the top shaders it shows only what it reflects, times this color."""
    ramp = RAMPS[ramp_name]
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            edge = x in (0, TILE - 1) or y in (0, TILE - 1)
            bevel = x in (1, TILE - 2) or y in (1, TILE - 2)
            mark = h((x + int(h(y, 3, seed) * 6)) // 5, y, seed) if lift else h(x, y, seed)  # metal has brushed strokes, not specks
            shade = 0 if edge else 3 + lift if bevel else (2 if mark > 0.25 else 1) + lift
            img.putpixel((x, y), ramp[shade])
    return img


def terrain_tiles():
    tiles = {
        "stone": stone(), "basalt": basalt(), "rubble": rubble(), "dirt": dirt(),
        "grass_top": grass_top(), "grass_side_overlay": grass_side_overlay(),
        "sand": sand(), "gravel": gravel(), "snow": snow(),
        "log_side": log_side(), "log_top": log_top(), "planks": planks(),
        "leaves": leaves(),
    }
    for name in ORES:
        tiles["ore_" + name] = ore(name)
    for name, ramp, seed, lift in (("copper", "copper", 241, 1), ("iron", "tin", 251, 1), ("coal", "coal", 261, 0)):
        tiles[name + "_block"] = storage(ramp, seed, lift)
    return tiles
