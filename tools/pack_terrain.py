"""Procedural terrain, ore and wood tiles. Every pixel comes from the shared
noise and the palette ramps; nothing is traced from any other artwork."""
from PIL import Image

from pack_palette import RAMPS, TILE, fbm, h, new_tile, noise_tile, pick, vnoise, vnoise_f

WARM_SPECK = (176, 138, 102, 255)


def stone(seed=11):
    img = noise_tile(RAMPS["slate"], seed, bias=-0.04, contrast=1.15)
    for y in range(TILE):
        for x in range(TILE):
            if (x + 3 * y + seed) % 11 == 0:  # faint diagonal strata hairline
                img.putpixel((x, y), pick(RAMPS["slate"], fbm(x, y, seed) - 0.12))
            if h(x, y, seed + 9) > 0.975:  # warm mineral speck in cool stone
                img.putpixel((x, y), WARM_SPECK)
    return img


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
    img = noise_tile(RAMPS["soil"], 41, contrast=1.1)
    for y in range(TILE):
        for x in range(TILE):
            if h(x, y, 43) > 0.94:
                img.putpixel((x, y), RAMPS["slate"][2])  # embedded pebbles
    return img


def grass_top():
    """Neutral gray: tinted at runtime by the grass color map."""
    return noise_tile(RAMPS["gray_tint"], 51, bias=-0.1, contrast=1.2)


def grass_side_overlay():
    img = new_tile()
    for x in range(TILE):
        depth = 3 + int(h(x, 0, 53) * 4)
        for y in range(depth):
            v = fbm(x, y, 54) - 0.15 * (y / depth)
            img.putpixel((x, y), pick(RAMPS["gray_tint"], v - 0.1))
    return img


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


def log_side():
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            grain = vnoise(x, y // 2 * 2, 101, 4) * 0.35 + (0.3 if x % 4 == 0 else 0.0)
            img.putpixel((x, y), pick(RAMPS["bark"], grain + h(x, y, 102) * 0.25))
    return img


def log_top():
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            d = max(abs(x - 7.5), abs(y - 7.5))
            ring = 0.5 + 0.35 * (1 if int(d) % 3 == 0 else -0.4) + h(x, y, 111) * 0.15
            img.putpixel((x, y), pick(RAMPS["bark"] if d > 6 else RAMPS["wood"], ring))
    return img


def planks():
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            board = y // 4
            v = vnoise(x + board * 5, y, 121, 8) * 0.5 + h(x, board, 122) * 0.35
            c = pick(RAMPS["wood"], v)
            if y % 4 == 3:
                c = RAMPS["wood"][0]
            img.putpixel((x, y), c)
    return img


def leaves():
    """Gray cutout with transparent holes, tinted by the foliage color map."""
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            if h(x, y, 131) > 0.22:
                img.putpixel((x, y), pick(RAMPS["gray_tint"], fbm(x, y, 132)))
    return img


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


def storage(ramp_name, seed):
    """Storage block: a framed plate in the material's ramp."""
    ramp = RAMPS[ramp_name]
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            edge = x in (0, TILE - 1) or y in (0, TILE - 1)
            bevel = x in (1, TILE - 2) or y in (1, TILE - 2)
            shade = 0 if edge else 3 if bevel else 2 if h(x, y, seed) > 0.25 else 1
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
    for name, seed in (("copper", 241), ("iron", 251), ("coal", 261)):
        tiles[name + "_block"] = storage(name, seed)
    return tiles
