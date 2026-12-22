"""Painters of the modern pack: flat bright fields with large soft shapes and no pixel noise.

Each painter takes the tile size and five tones, dark to light, sampled from the default
tile of the same name, so both packs agree on what color a block is. Everything tiles.
`PAINTERS` maps texture names to painters; other tiles get `polish`."""
import math
import re

from PIL import Image, ImageEnhance

from pack_palette import h, leaning


def mix(a, b, t):
    return tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3)) + (255,)


# Middle tone of the blocks that set the look of the whole pack; other tiles derive theirs.
ANCHORS = {"stone": "#aaaaad", "deep_stone": "#7f7f85", "deco_stone_brick": "#96929f", "dirt": "#9c6f4e", "planks": "#dcae78", "log_side": "#805a44", "log_top": "#d2a26c",
           "grass_top": "#c6c6c6", "leaves": "#c4c4c4", "chest_side": "#dca060", "chest_top": "#dca060", "chest_front": "#dca060",
           "chest_latch": "#f6c945", "workbench_edge": "#e2b781", "workbench_leg": "#a8744a", "ladder_rail": "#d9a066", "torch_stick": "#a8744a"}


def _lift(color):
    """Brighter, with the color strength that brightening takes away put back."""
    up = [255 * (v / 255) ** 0.62 for v in color[:3]]
    mean = sum(up) / 3
    return tuple(max(0, min(255, mean + (v - mean) * 1.5)) for v in up)


def tones(img, name=""):
    """Five tones, dark to light, around the middle color of a tile. The brightness steps are
    fixed, so every surface reads equally clearly; a second hue in the tile tints the ends."""
    px = sorted((p for p in img.convert("RGBA").getdata() if p[3] > 127), key=lambda p: p[0] * 3 + p[1] * 6 + p[2])
    if not px:
        return [(0, 0, 0, 255)] * 5
    if name in ANCHORS:
        mid = low = high = tuple(int(ANCHORS[name][i:i + 2], 16) for i in (1, 3, 5))
    else:
        low, mid, high = (_lift(px[int(q * (len(px) - 1))]) for q in (0.15, 0.5, 0.85))
    dark, light = (0, 0, 0), (255, 255, 255)
    return [mix(low, dark, 0.42), mix(mix(low, mid, 0.5), dark, 0.16), mix(mid, dark, 0), mix(mix(high, mid, 0.5), light, 0.1),
            mix(mix(high, mid, 0.5), light, 0.26)]


def _tile(size, fn):
    """`fn(x, y)` in 32-unit coordinates; returns a color or None for transparent."""
    img, k = Image.new("RGBA", (size, size), (0, 0, 0, 0)), 32 / size
    for y in range(size):
        for x in range(size):
            c = fn(x * k, y * k)
            if c:
                img.putpixel((x, y), c)
    return img


def _patch(x, y, seed, cells=4):
    """Smooth tiling noise in 0..1."""
    u, v = x / 32 * cells, y / 32 * cells
    a, b = int(u), int(v)
    s, t = (w * w * (3 - 2 * w) for w in (u - a, v - b))
    p = [h((a + i) % cells, (b + j) % cells, seed) for j in (0, 1) for i in (0, 1)]
    return (p[0] * (1 - s) + p[1] * s) * (1 - t) + (p[2] * (1 - s) + p[3] * s) * t


def _wrap(d):
    return (d + 16) % 32 - 16


def _field(t, seed):
    return lambda x, y: mix(t[2], t[3], _patch(x, y, seed) * 0.7)


def soft(size, t, seed=1):
    return _tile(size, _field(t, seed))


def pebbles(size, t, seed=21):
    stones = [(h(i, 0, seed) * 32, h(i, 1, seed) * 32, 1.4 + h(i, 2, seed) * 1.8, h(i, 3, seed)) for i in range(14)]
    ground = _field(t, seed + 1)

    def f(x, y):
        for a, b, r, k in stones:
            if _wrap(x + 0.5 - a) ** 2 + _wrap(y + 0.5 - b) ** 2 < r * r:
                return mix(t[2], t[4], 0.6) if k > 0.5 else mix(t[2], t[1], 0.7)
        return ground(x, y)
    return _tile(size, f)


def _cells(t, seed, count=9, gap=1.1):
    seeds = [(h(i, 0, seed) * 32, h(i, 1, seed) * 32, h(i, 2, seed)) for i in range(count)]

    def f(x, y):
        near = sorted((math.hypot(_wrap(x - a), _wrap(y - b)), k) for a, b, k in seeds)
        c = mix(t[2], t[3], near[0][1])
        return mix(c, t[1], 0.55) if near[1][0] - near[0][0] < gap else c
    return f


def rock(size, t, seed=42):
    return _tile(size, _cells(t, seed))


def shingle(size, t, seed=45):
    """Many small stones close together."""
    return _tile(size, _cells([t[0], t[0], t[1], t[4]], seed, 34, 0.9))


def turf(size, t, seed=7):
    ground = _field(t, seed)

    def f(x, y):
        for i in range(9):
            dx, dy = (x - int(h(i, 0, seed) * 32)) % 32, (y - int(h(i, 1, seed) * 32)) % 32
            if dx < 2 and dy < 5 - dx:
                return t[4] if i % 3 else t[1]
        return leaning(ground(x, y), _patch(x, y, seed + 3, 3))
    return _tile(size, f)


def fringe(size, t):
    """Turf hanging over a side face; clear below."""
    return _tile(size, lambda x, y: (t[4] if y < 2 else t[2]) if y < 7 + round(2.2 * math.sin(x * math.tau / 16)) else None)


def bark(size, t):
    def f(x, y):
        k = int(x) % 8
        return mix(t[2], t[0], 0.6) if k == 7 else mix(t[2], t[4], 0.5) if k == 0 else mix(t[2], t[1], 0.5 * _patch(x, y, 51))
    return _tile(size, f)


def rings(size, t):
    def f(x, y):
        x, y = x - 15.5, y - 15.5
        return mix(t[0], t[1], 0.5) if max(abs(x), abs(y)) > 13.4 else t[3] if int(math.hypot(x, y) / 3) % 2 else t[4]
    return _tile(size, f)


def boards(size, t):
    shade = [mix(t[2], t[3], k) for k in (0.4, 0.8, 0.1, 0.6)]

    def f(x, y):
        r = int(y) // 8
        if int(y) % 8 == 7 or int(x) == (10, 26, 4, 20)[r]:
            return mix(shade[r], t[0], 0.6)
        return mix(shade[r], (255, 250, 240), 0.28) if int(y) % 8 == 0 else shade[r]
    return _tile(size, f)


def bricks(size, t):
    def f(x, y):
        r, o = int(y) // 8, (int(y) // 8 % 2) * 8
        if int(y) % 8 == 7 or (int(x) + o) % 16 == 15:
            return mix(t[1], t[0], 0.7)
        c = mix(t[2], t[3], h((int(x) + o) % 32 // 16, r, 95))
        return mix(c, (255, 255, 255), 0.2) if int(y) % 8 == 0 else c
    return _tile(size, f)


def leaves(size, t):
    spots = [(h(i, 0, 71) * 32, h(i, 1, 71) * 32, i % 4) for i in range(46)]

    def f(x, y):
        best = None
        for a, b, k in spots:
            dx, dy = _wrap(x + 0.5 - a), _wrap(y + 0.5 - b)
            d = dx * dx + dy * dy
            if d < 11:
                best = (t[2], t[3], t[4], mix(t[2], t[3], 0.5))[k] if d < 7.5 or dy < 0 else t[1]
        return best
    return _tile(size, f)


def ore(img, plain, base):
    """Mineral pixels of `img`, those that differ from the `plain` rock tile, set into the smooth rock `base`."""
    out, k = base.copy(), base.width // img.width
    for y in range(base.height):
        for x in range(base.width):
            p, q = img.getpixel((x // k, y // k)), plain.getpixel((x // k, y // k))
            if sum(abs(p[i] - q[i]) for i in range(3)) > 40:
                out.putpixel((x, y), mix(p, (255, 255, 255), 0.1))
    return out


def polish(img):
    """Default art drawn at the pack's size, brighter and stronger in color; the shapes stay."""
    alpha = img.getchannel("A")
    rgb = img.convert("RGB").point([round(255 * (v / 255) ** 0.8) for v in range(256)] * 3)
    rgb = ImageEnhance.Color(rgb).enhance(1.12)
    rgb.putalpha(alpha)
    return rgb


def lifted(img):
    """Default art drawn at the pack's size, as bright as the surfaces that `tones` paints; the shapes stay."""
    out = img.convert("RGBA")
    px = out.load()
    for y in range(out.height):
        for x in range(out.width):
            if px[x, y][3]:
                px[x, y] = (*(round(v) for v in _lift(px[x, y])), px[x, y][3])
    return out


def panel(size, t):
    """One plain piece with a lit upper and a shaded lower edge."""
    return _tile(size, lambda x, y: t[4] if x < 1 or y < 1 else t[1] if x >= 31 or y >= 31 else t[2])


def banded(size, t):
    """Chest wall: boards between two dark straps."""
    wood = [mix(t[2], t[3], 0.2), mix(t[2], t[3], 0.9)]

    def f(x, y):
        if x < 4 or x >= 28:
            return t[0] if 3 <= x < 4 or 28 <= x < 29 else mix(t[0], t[1], 0.5)
        return mix(wood[0], t[0], 0.5) if int(y) % 8 == 7 else wood[int(y) // 8 % 2]
    return _tile(size, f)


PAINTERS = [(re.compile(p), fn) for p, fn in (
    (r"chest(_copper|_iron|_t3)?_(side|top|front)|freq_chest_(side|top|front)", banded),
    (r"workbench_(edge|leg)|ladder_rail|torch_stick|chest(_[a-z0-9]+)?_latch|table_top", panel),
    (r"furnace_side", bricks),
    (r"leaves(_[a-z]+)?(?<!_clump)", leaves),
    (r"(log(?!_birch)(_[a-z]+)?|harmony_wood_log)_side|dark_wood", bark),
    (r"log(_[a-z]+)?_top|harmony_wood_log_end", rings),
    (r"planks(_[a-z]+)?|harmony_wood_planks|reef_bridge_plank|bench_board|workbench_side", boards),
    (r"(deep_|moss_|lime)?stone|basalt|cooled_basalt|slag_rock|glassy_rock|reef_(crystal|slag)_rock|volcanic_glass|realm_ground_\d|bedrock|rubble"
     r"|deco_aged_cobble|clump_rock", rock),
    (r"dirt|topsoil_loam|soil_[a-z]+|silt|clay|permafrost|regolith_t\d|reef_tundra_soil|biome_surface_riverbank", pebbles),
    (r"gravel|biome_surface_gravel_flat", shingle),
    (r"sand|red_sand|snow|vacuum_dust|concrete|biome_surface_snow_ridge|dye_[a-z]+|terracotta", soft),
    (r"grass_top|biome_surface_[a-z_]+(?<!_side)", turf),
    (r"brick|ruin_brick|deco_aged_brick|deco_stone_brick|vault_slate_brick|deco_star_ceramic_brick", bricks),
)]


def painter(name):
    return next((fn for pattern, fn in PAINTERS if pattern.fullmatch(name)), None)
