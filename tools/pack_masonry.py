"""Building blocks: one set of surface patterns, applied to many materials.

A pattern is a function of (ramp, seed) returning a 16-native tile. The table at the
end pairs every building block with a pattern and a ramp, so a new material is one
line. Slabs, stairs and pillars that share a pattern also share its look."""
from pack_chests import mix, rim
from pack_palette import RAMPS, TILE, blend, centered, h, new_tile, pick, ramp, vnoise

DARK, LIGHT = (20, 16, 34), (255, 246, 226)
BRICK = ramp("#4a2622", "#7a3b30", "#98503e", "#b2664e", "#cc8568")
MARBLE = ramp("#a7a3ae", "#c2bfc8", "#d8d5da", "#e8e6e8", "#f7f5f4")
CONCRETE = ramp("#6f7276", "#84878a", "#96999b", "#a6a9aa", "#b8bbbb")
GLAZE = ramp("#2f6f78", "#3f8f94", "#58aaa8", "#7cc4bc", "#a8dfd2")
CREAM = ramp("#8f8372", "#b8ab95", "#d6cab2", "#e8dec8", "#f7f0de")
ARCANE = ramp("#2f2c36", "#403d4a", "#555162", "#6e6a7c", "#8d899b")
AGED = ramp("#33352f", "#4a4d43", "#62665a", "#7b7f70", "#979b89")
STAR = ramp("#3a3f63", "#575e8c", "#7c84b4", "#a9b0d8", "#dadff6")
STELLAR = ramp("#5b3f1e", "#8a6430", "#b98d48", "#dfb768", "#fbe3a0")
CATALYST = ramp("#1d4640", "#2c6b5e", "#40917c", "#64b99b", "#9ee2c2")
PRIMAL = ramp("#3d1f45", "#5f3068", "#86478e", "#b06cb4", "#dba2da")
VOID = ramp("#0b0a16", "#14112a", "#1f1a40", "#2f2760", "#4a3f8c")
HARMONY = ramp("#3b5a58", "#547c74", "#74a093", "#9cc4b0", "#c8e4d0")
RESIN = ramp("#5e2c14", "#86451c", "#ad6228", "#cd813a", "#e7a55a")
VAULT = ramp("#1d2030", "#2b2f44", "#3a405a", "#4c5373", "#666e92")
SPONGE = ramp("#8a6a1c", "#b48e2a", "#d3ad3c", "#e7c95a", "#f6e288")
ACCENT = {"violet": RAMPS["violet"], "teal": RAMPS["glow"], "gold": RAMPS["gold"]}


def tile(color):
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            img.putpixel((x, y), color(x, y))
    return img


def grain(x, y, seed, v=0.5, wide=0.3, fine=0.2):
    return v + centered(vnoise(x, y, seed, 2), wide) + centered(h(x, y, seed + 1), fine)


def bricks(r, seed):
    """Running bond, each brick with its own tone and a lit upper edge."""
    def color(x, y):
        row = y // 4
        along = x + row % 2 * 4
        if y % 4 == 3 or along % 8 == 7:
            return pick(r, 0.08)
        v = 0.52 + centered(h(along % TILE // 8, row, seed), 0.34) + (0.14 if y % 4 == 0 else 0)
        return pick(r, v + centered(h(x, y, seed + 1), 0.16))
    return tile(color)


def ashlar(r, seed):
    """Two courses of large dressed stones."""
    def color(x, y):
        row = y // 8
        along = (x + row * 8) % TILE
        c = pick(r, grain(x, y, seed, 0.54 + centered(h(along // 16, row, seed + 2), 0.2), 0.2, 0.12))
        if y % 8 == 7 or along == 15:
            return pick(r, 0.08)
        return mix(c, LIGHT, 0.16) if y % 8 == 0 or along == 0 else c
    return tile(color)


def cobbles(r, seed):
    """Rounded stones: every pixel belongs to its nearest of nine wrapped centers."""
    stones = [(gx * 5.33 + h(gx, gy, seed) * 3, gy * 5.33 + h(gx, gy, seed + 1) * 3, h(gx, gy, seed + 2))
              for gx in range(3) for gy in range(3)]

    def color(x, y):
        near = sorted((((x - a + 8) % 16 - 8) ** 2 + ((y - b + 8) % 16 - 8) ** 2, tone, b) for a, b, tone in stones)
        if near[1][0] - near[0][0] < 5:
            return pick(r, 0.08)
        lift = 0.14 if (y - near[0][2] + 8) % 16 - 8 < 0 else 0
        return pick(r, 0.42 + near[0][1] * 0.26 + lift + centered(h(x, y, seed + 3), 0.16))
    return tile(color)


def tiles(r, seed, n=8, other=None):
    """Square glazed tiles `n` pixels wide; `other` alternates a second ramp."""
    def color(x, y):
        c = other if other and (x // n + y // n) % 2 else r
        if x % n == n - 1 or y % n == n - 1:
            return pick(r, 0.1)
        shine = 0.2 if x % n + y % n < 2 else 0.0
        return pick(c, 0.6 + centered(h(x // n, y // n, seed), 0.16) + shine)
    return tile(color)


def smooth(r, seed):
    """Cast surface: soft mottling and a faint panel edge."""
    return tile(lambda x, y: rim(pick(r, grain(x, y, seed, 0.5, 0.35, 0.18)), x, y, 0, 0, 16, 16))


def veined(r, seed):
    """Polished stone with two wandering veins."""
    def color(x, y):
        v = grain(x, y, seed, 0.72, 0.2, 0.1)
        bend = int(vnoise(x, y, seed + 3, 4) * 6)
        if (x + y + bend) % 16 == 3 or (x * 2 - y + bend) % 32 == 9:
            v -= 0.42
        return pick(r, v)
    return tile(color)


def plate(r, seed):
    """Riveted metal sheet."""
    def color(x, y):
        c = pick(r, 0.52 + centered(h(x // 3, y, seed), 0.22))
        if x in (2, 13) and y in (2, 13):
            return pick(r, 0.95)
        if x in (2, 13) and y in (3, 14):
            return pick(r, 0.1)
        return rim(c, x, y, 0, 0, 16, 16)
    return tile(color)


def grate(r, seed):
    """Metal lattice over darkness."""
    def color(x, y):
        if x % 4 < 2 or y % 4 < 2:
            lit = 0.7 if x % 4 == 0 or y % 4 == 0 else 0.4
            return pick(r, lit + centered(h(x, y, seed), 0.12))
        return mix(r[0], DARK, 0.6)
    return tile(color)


def pillar(r, seed):
    """Fluted shaft between a base and a capital."""
    flute = (0.3, 0.55, 0.78, 0.55)

    def color(x, y):
        if y < 2 or y > 13:
            return rim(pick(r, 0.62 + centered(h(x // 2, y, seed), 0.12)), x, y, 0, 0 if y < 2 else 14, 16, 2 if y < 2 else 16)
        return pick(r, flute[x % 4] + centered(h(x, y // 2, seed + 1), 0.12))
    return tile(color)


def chiseled(r, seed, accent=None):
    """A framed panel around a square ring."""
    def color(x, y):
        d = int(max(abs(x - 7.5), abs(y - 7.5)))
        c = pick(r, 0.55 + centered(h(x, y, seed), 0.14))
        if d == 6 or d == 3:
            return pick(r, 0.1)
        if d <= 1 and accent:
            return pick(accent, 0.75)
        return mix(c, LIGHT, 0.18) if d in (5, 2) and (x < 8 and y < 8) else c
    return tile(color)


def cracked(base, r, seed):
    """`base` with a dark jagged crack from top to bottom and two side branches."""
    img, x = base.copy(), 5 + int(h(0, 0, seed) * 6)
    for y in range(TILE):
        x = max(1, min(14, x + int(h(y, 1, seed) * 3) - 1))
        img.putpixel((x, y), r[0])
        if y in (4, 10):
            for k in range(1, 5):
                px = (x + k * (1 if y == 4 else -1)) % TILE
                img.putpixel((px, min(15, y + k // 2)), r[0])
    return img


def overgrown(base, seed):
    """`base` with moss creeping down from the top edge and in patches."""
    img = base.copy()
    for y in range(TILE):
        for x in range(TILE):
            if vnoise(x, y, seed, 4) + 0.5 * h(x, y, seed + 1) - y * 0.035 > 0.72:
                img.putpixel((x, y), pick(RAMPS["leaf"], grain(x, y, seed + 2, 0.5)))
    return img


def glass(r, seed, frame=None):
    """Clear pane in a frame: glints only, so most of it is see-through."""
    img, edge = new_tile(), frame or r
    for i in range(TILE):
        for p in ((i, 0), (0, i)):
            img.putpixel(p, pick(edge, 0.75))
        for p in ((i, 15), (15, i)):
            img.putpixel(p, pick(edge, 0.35))
    for x, y in ((3, 5), (4, 4), (5, 3), (3, 7), (4, 6), (5, 5), (6, 4), (10, 12), (11, 11), (12, 10)):
        img.putpixel((x, y), pick(r, 0.95))
    return img


def lamp(r, seed, glow, dimmest=0.36):
    """A bright core behind a metal cage. The glow fades from the middle and flickers a little from pixel
    to pixel, so that a pane is not one flat color."""
    def color(x, y):
        d = max(abs(x - 7.5), abs(y - 7.5))
        if d > 6 or (x in (5, 10) or y in (5, 10)) and d > 1:
            return rim(pick(r, 0.45 + centered(h(x, y, seed), 0.14)), x, y, 0, 0, 16, 16)
        fade = (((x - 7.5) ** 2 + (y - 7.5) ** 2) ** 0.5 / 8.5) ** 1.3
        return blend(glow, max(dimmest, 1 - fade * 0.7 + centered(h(x, y, seed + 1), 0.22)))
    return tile(color)


def glyph(base, accent):
    """A carved rune glowing on `base`."""
    img = base.copy()
    lines = [(8, y) for y in range(3, 13)] + [(5 + k, 6 - k) for k in range(3)] + [(8 + k, 4 + k) for k in range(4)]
    for x, y in lines + [(k, 10) for k in range(5, 12)]:
        img.putpixel((x, y), pick(accent, 0.8))
    return img
