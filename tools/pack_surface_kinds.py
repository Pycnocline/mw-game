"""Surface kinds: turn a finished color tile into its surface map.

A surface map has the size of its tile and four linear channels: R smoothness, G metal
(0 or 255), B glow mask, A height, where 255 is the block's face and the full range is a
quarter block. Heights come in flat steps on the drawn pixels, never as smooth noise, and
never reach 0, so tools that clear fully transparent pixels keep the other channels.
Every kind is a function `tile -> map`; `pack_surface_rules` says which tile takes which."""
from PIL import Image

from pack_palette import RAMPS

FACE = 255
SHELL_DARK = {c[:3] for c in RAMPS["hull"][:3]}
GLASS_EDGE = {c[:3] for c in RAMPS["hull"][:4]}
SIGNS = {c[:3] for name in ("glow", "amber", "teal", "violet", "tubegreen", "crystal", "water", "frost", "sulfur", "gold", "copper", "vine")
         for c in RAMPS[name][1:]} | {c[:3] for name in ("snow", "quartz", "pearl", "glass", "leaf", "tin", "zinc") for c in RAMPS[name][3:]}


def lum(p):
    return p[0] * 0.299 + p[1] * 0.587 + p[2] * 0.114


class Art:
    """A tile as rows of brightness; `None` marks holes."""

    def __init__(self, tile):
        self.tile = tile.convert("RGBA")
        self.w, self.h = tile.size
        px = self.px = self.tile.load()
        self.light = [[lum(px[x, y]) if px[x, y][3] > 0 else None for x in range(self.w)] for y in range(self.h)]
        self.sorted = sorted(v for row in self.light for v in row if v is not None) or [0]
        cut = len(self.sorted) // 20
        self.low, self.high = self.sorted[cut], self.sorted[-1 - cut]

    def rank(self, count):
        """Brightness as `count` flat steps in 0..1; a lone pixel joins its closest neighbor's step."""
        span = max(self.high - self.low, 1)
        raw = [[None if v is None else round(max(0, min(1, (v - self.low) / span)) * (count - 1)) for v in row] for row in self.light]
        out = [row[:] for row in raw]
        for y in range(self.h):
            for x in range(self.w):
                near = [raw[(y + b) % self.h][(x + a) % self.w] for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1))]
                near = [n for n in near if n is not None]
                if raw[y][x] is not None and near and raw[y][x] not in near:
                    out[y][x] = min(near, key=lambda n: (abs(n - raw[y][x]), n))
        return [[None if v is None else v / (count - 1) for v in row] for row in out]

    def paint(self, pixel):
        """`pixel(x, y)` returns the four channels of an opaque pixel."""
        out = Image.new("RGBA", (self.w, self.h), (0, 0, 0, FACE))
        px = out.load()
        for y in range(self.h):
            for x in range(self.w):
                if self.light[y][x] is not None:
                    r, g, b, a = pixel(x, y)
                    px[x, y] = tuple(max(0, min(255, round(v))) for v in (r, g, b)) + (max(1, min(255, round(a))),)
        return out


def flat(smooth, metal=0):
    return lambda tile: Art(tile).paint(lambda x, y: (smooth, metal, 0, FACE))


def grain(depth, smooth, steps=4, wet=0):
    """Loose or rough ground: lighter pixels stand higher. `wet` is the smoothness of the lowest step.
    A tile painted in nearly one tone gets nearly no relief, or its soft gradients would turn into contour lines."""
    def kind(tile):
        art = Art(tile)
        rank, cut = art.rank(steps), depth * min(1, (art.high - art.low) / 40) ** 2
        return art.paint(lambda x, y: (wet if wet and rank[y][x] < 0.34 else smooth + 24 * rank[y][x], 0, 0, FACE - cut * (1 - rank[y][x])))
    return kind


def jointed(depth, smooth, metal=0, joint=0.16):
    """Flat pieces with sunk joints: bricks, boards, plates. A joint holds the darkest tone of the tile."""
    def kind(tile):
        art = Art(tile)
        rank, edge = art.rank(3), art.sorted[0] + (art.sorted[-1] - art.sorted[0]) * joint

        def pixel(x, y):
            if art.light[y][x] <= edge:
                return smooth * 0.45, 0, 0, FACE - depth
            return smooth + 16 * rank[y][x], metal, 0, FACE
        return art.paint(pixel)
    return kind


def glowing(smooth, floor=0.0):
    """Light all over, fully at the brightest pixels: flames, lava, tube cores."""
    def kind(tile):
        art = Art(tile)
        top = max(art.sorted[-1], 1)
        return art.paint(lambda x, y: (smooth, 0, 255 * max(floor, (art.light[y][x] / top) ** 1.5), FACE))
    return kind


def lamp(smooth, share=0.5):
    """A light field in a frame. The frame is dim, or gray and outside the middle of the tile."""
    def kind(tile):
        art = Art(tile)
        top = max(art.sorted[-1], 1)

        def pixel(x, y):
            v, p, middle = art.light[y][x] / top, art.px[x, y], all(abs(2 * a + 1 - n) < n / 2 for a, n in ((x, art.w), (y, art.h)))
            field = v > share and (middle or max(p[:3]) - min(p[:3]) > 0.42 * max(p[:3]))
            return (smooth, 0, 255 * v * v, FACE - 16) if field else (120, 0, 0, FACE)
        return art.paint(pixel)
    return kind


def hearth(smooth):
    """Masonry or metal around an open fire; only the flames glow."""
    def kind(tile):
        art = Art(tile)

        def pixel(x, y):
            r, g, b, _ = art.px[x, y]
            return (60, 0, r, FACE - 48) if r - b > 90 and r > 130 else (smooth, 0, 0, FACE)
        return art.paint(pixel)
    return kind


def shell(smooth, metal=255, lit=True):
    """Machine face drawn in the shared ramps at 16 px: plates, dark recesses, and signs behind
    glass. Only a sign with dark glass on two opposite sides of it glows, so painted trim, tier
    corners and rivets stay plain."""
    def kind(tile):
        art = Art(tile)

        def dark(x, y, tones=SHELL_DARK):
            return 2 <= x < 14 and 2 <= y < 14 and (art.px[x, y][:3] in tones or art.light[y][x] is not None and art.light[y][x] < 22)

        def sign(p):
            return p[:3] in SIGNS or max(p[:3]) > 130 and max(p[:3]) - min(p[:3]) > 0.45 * max(p[:3])

        def pixel(x, y):
            row, col = [dark(i, y, GLASS_EDGE) for i in range(16)], [dark(x, i, GLASS_EDGE) for i in range(16)]
            glass = 2 <= x < 14 and 2 <= y < 14 and (any(row[:x]) and any(row[x + 1:]) or any(col[:y]) and any(col[y + 1:]))
            if dark(x, y):
                return 220 if glass else 90, 0, 0, FACE - 32
            if glass and sign(art.px[x, y]):
                return 220, 0, 255 if lit else 0, FACE - 32
            shiny = metal and art.light[y][x] > 85  # darker metal would render black
            return smooth, 255 if shiny else 0, 0, FACE
        return art.paint(pixel)
    return kind


def ore(shine, metal, rock):
    """Rock of the host tile; the mineral pixels, given by `mineral(x, y)`, shine at face height."""
    def kind(tile, mineral):
        base, art = rock(tile), Art(tile)
        host = base.load()
        return art.paint(lambda x, y: (shine, metal, 0, FACE) if mineral(x, y) else host[x, y])
    return kind
