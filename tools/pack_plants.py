"""Cross plants drawn natively at any tile size from vector shapes: tapering blades,
petal heads, fern fronds, mushroom caps, needle tiers and twig bushes.

Plants are cutouts: every pixel is fully opaque or fully transparent (the renderer
does not blend them), so shapes are drawn oversampled, thresholded, and averaged
down with their own colors only (no dark fringe). Lit from the top left: the left
half of each blade or petal takes the lighter tone. Seeds make the layout
deterministic. Rules: docs/design/art/style-guide.md, section plants."""
import math

from PIL import Image, ImageChops

from pack_canvas import Canvas
from pack_palette import RAMPS, h

LEAF, VINE, FROST, TEAL = RAMPS["herb"], RAMPS["vine"], RAMPS["frost"], RAMPS["teal"]
BARK, WOOD, SAND = RAMPS["bark"], RAMPS["wood"], RAMPS["sand"]
EMBER = [(74, 20, 24, 255), (138, 42, 40, 255), (200, 72, 60, 255), (240, 122, 90, 255), (255, 200, 168, 255)]
PINK = [(122, 40, 82, 255), (176, 64, 116, 255), (220, 104, 152, 255), (244, 156, 190, 255), (255, 212, 228, 255)]
_GOLD, _WHITE = RAMPS["amber"], RAMPS["snow"]
UNDER_PETALS = 1.75  # painted heads stay a little smaller than the petals set around them, see pack_petals
# Flowers with one blossom on a stem: petal ramp, center color, seed.
BLOOMS = {
    "bloom_gold": (_GOLD, _GOLD[4], 520), "bloom_blue": (RAMPS["water"], _WHITE[4], 521), "bloom_white": (_WHITE, _GOLD[3], 522),
    "bloom_violet": (RAMPS["violet"], _GOLD[4], 523), "bog_flower": (RAMPS["violet"], _WHITE[4], 527),
    "bloom_red": (EMBER, _GOLD[4], 528), "bloom_pink": (PINK, _GOLD[4], 529),
}


class Cutout(Canvas):
    """A canvas whose result has binary alpha and no color bleed at the edges."""

    def __init__(self, size=16):
        super().__init__(size)
        self.ss = max(self.ss, 4)  # always oversample: even 16 px gets clean shapes
        self.k = size * self.ss / 16
        self.img = Image.new("RGBA", (size * self.ss, size * self.ss), (0, 0, 0, 0))
        from PIL import ImageDraw
        self.draw = ImageDraw.Draw(self.img)

    def image(self):
        alpha = self.img.getchannel("A").point(lambda v: 255 if v >= 128 else 0)
        rgb = ImageChops.multiply(self.img.convert("RGB"), Image.merge("RGB", (alpha, alpha, alpha)))
        n = self.size
        rgb, alpha = rgb.resize((n, n), Image.BOX), alpha.resize((n, n), Image.BOX)
        out = Image.new("RGBA", (n, n), (0, 0, 0, 0))
        for y in range(n):
            for x in range(n):
                a = alpha.getpixel((x, y))
                if a >= 128:
                    r, g, b = (min(255, v * 255 // a) for v in rgb.getpixel((x, y)))
                    out.putpixel((x, y), (r, g, b, 255))
        return out


def ellipse(c, cx, cy, rx, ry, color, rot=0.0, n=20):
    pts = []
    for i in range(n):
        a = 2 * math.pi * i / n
        x, y = rx * math.cos(a), ry * math.sin(a)
        pts.append((cx + x * math.cos(rot) - y * math.sin(rot), cy + x * math.sin(rot) + y * math.cos(rot)))
    c.poly(pts, color)


def blade(c, x, top, ramp, lean=0.0, width=1.6, base=16):
    """A tapering blade from (x, base) to its tip at height `top`; the left half is lit."""
    left, right, mid = [], [], []
    for i in range(9):
        t = i / 8
        cx, cy = x + lean * t * t, base - (base - top) * t
        w = width * (1 - t) * 0.5 + 0.08
        left.append((cx - w, cy))
        right.append((cx + w, cy))
        mid.append((cx, cy))
    c.poly(left + right[::-1], ramp[2])
    c.poly(left + mid[::-1], ramp[3])
    c.poly(left[5:] + right[5:][::-1], ramp[4])


def tuft(c, xs, tops, ramp, lean, seed, width=1.8):
    for i, (x, top) in enumerate(zip(xs, tops)):
        blade(c, x, top, ramp, lean * (1 if i % 2 else -1) * (0.6 + h(i, 0, seed)), width)


def stem(c, x, top, lean=0.6):
    pts = [(x + lean * math.sin((16 - y) / 5), y) for y in (16, 13, 10, 7, top)]
    for p0, p1 in zip(pts, pts[1:]):
        c.line(p0, p1, 0.9, LEAF[2])
    c.line((pts[0][0] - 0.3, 16), (pts[2][0] - 0.3, pts[2][1]), 0.35, LEAF[3])
    return pts[-1]


def head(c, cx, cy, petals, center, r=2.1):
    for i in range(5):
        a = -math.pi / 2 + 2 * math.pi * i / 5
        ellipse(c, cx + r * 0.7 * math.cos(a), cy + r * 0.7 * math.sin(a), r * 0.75, r * 0.5, petals[3 if i < 3 else 2], a)
    ellipse(c, cx - 0.2, cy - 0.2, r * 0.55, r * 0.55, petals[4])
    ellipse(c, cx, cy, r * 0.38, r * 0.38, center)


def bloom(size, petals, center, seed, r=2.1):
    c = Cutout(size)
    tuft(c, [3, 12.5], [11, 12], LEAF, 1.2, seed, 1.4)
    tx, ty = stem(c, 8, 4 + seed % 3)
    blade(c, 8, 12, LEAF, -2.4, 1.6, 14)
    blade(c, 8, 11, LEAF, 2.6, 1.6, 13)
    head(c, tx, ty, petals, center, r)
    return c.image()


def tall_grass(size):
    c = Cutout(size)
    tuft(c, [2, 4.5, 7, 8.5, 10.5, 12.5, 14], [3, 7, 2, 6, 4, 8, 5], LEAF, 2.4, 501)
    return c.image()


def grass_tuft(size, ramp=LEAF, seed=502):
    c = Cutout(size)
    tuft(c, [4, 6.5, 8, 10, 12], [9, 11, 8, 10, 12], ramp, 1.6, seed)
    return c.image()


def snow_tuft(size):
    c = Cutout(size)
    tuft(c, [4, 7, 10, 12], [10, 8, 11, 9], FROST, 1.4, 504)
    for x, y in ((3.2, 9), (7.6, 7), (10.8, 10), (5.6, 10.6)):
        ellipse(c, x, y, 0.8, 0.6, RAMPS["snow"][4])
    return c.image()


def fern(size, ramp=LEAF):
    c = Cutout(size)
    for side in (-1, 1):
        pts = [(8 + side * 6.5 * t, 15 - 12 * math.sin(t * 1.5) * 0.9 - 3 * t * t) for t in (0.0, 0.2, 0.4, 0.6, 0.8, 1.0)]
        for p0, p1 in zip(pts, pts[1:]):
            c.line(p0, p1, 0.8, ramp[2])
        for i, (x, y) in enumerate(pts[1:], 1):
            size_l = 2.0 - i * 0.22
            ellipse(c, x, y - 0.8, size_l * 0.5, size_l, ramp[3 if side < 0 else 2], side * 0.7)
            ellipse(c, x, y + 0.9, size_l * 0.4, size_l * 0.8, ramp[1], -side * 0.7)
    c.line((8, 16), (8, 5), 1.0, ramp[2])
    ellipse(c, 8, 4.8, 0.8, 1.8, ramp[4])
    return c.image()


def mushroom(c, cx, top, w, cap, stemc):
    c.poly([(cx - 0.7, 15.5), (cx - 0.5, top + 1), (cx + 0.5, top + 1), (cx + 0.9, 15.5)], stemc[3])
    c.poly([(cx - 0.7, 15.5), (cx - 0.5, top + 1), (cx, top + 1), (cx - 0.2, 15.5)], stemc[4])
    pts = [(cx - w * math.cos(a), top + 1.2 - w * 0.75 * math.sin(a)) for a in [i * math.pi / 8 for i in range(9)]]
    c.poly(pts, cap[2])
    c.poly(pts[:5] + [(cx, top + 1.2)], cap[3])
    c.rect(cx - w, top + 1.1, cx + w, top + 1.9, cap[1])
    for dx, dy in ((-0.45, 0.35), (0.3, 0.5), (0.55, 0.2)):
        ellipse(c, cx + dx * w, top + 1.2 - w * dy, 0.5, 0.4, cap[4])


def shroom(size, cap, stemc):
    c = Cutout(size)
    mushroom(c, 5, 10, 3.1, cap, stemc)
    mushroom(c, 11, 7.5, 4.0, cap, stemc)
    return c.image()


def needle_shrub(size):
    c = Cutout(size)
    c.rect(7.4, 13, 8.8, 16, BARK[2])
    for i, (y0, w) in enumerate(((3, 2.8), (6.5, 4.0), (10, 5.3))):
        tier = [(8, y0), (8 + w, y0 + 4.4), (8 - w, y0 + 4.4)]
        c.poly(tier, LEAF[1 + (i == 0)])
        c.poly([(8, y0), (8, y0 + 4.4), (8 - w, y0 + 4.4)], LEAF[3])
        for k in range(3):
            c.line((8 - w * (0.2 + 0.25 * k), y0 + 4.2), (8 - w * (0.1 + 0.2 * k), y0 + 2.2), 0.3, LEAF[4])
    return c.image()


def pine_sprout(size):
    c = Cutout(size)
    c.line((8, 16), (8, 7), 0.9, BARK[2])
    for i, (y0, w) in enumerate(((6, 1.8), (8.5, 2.6), (11, 3.4))):
        c.poly([(8, y0), (8 + w, y0 + 2.6), (8 - w, y0 + 2.6)], LEAF[1 + (i == 0)])
        c.poly([(8, y0), (8, y0 + 2.6), (8 - w, y0 + 2.6)], LEAF[3])
    return c.image()


def ice_bloom(size, ice):
    c = Cutout(size)
    for x, top, w in ((4, 8, 1.6), (8, 3.5, 2.2), (12, 9, 1.5)):
        c.poly([(x - w, 16), (x - w * 0.8, top + 2), (x, top), (x + w * 0.8, top + 2), (x + w, 16)], ice[2])
        c.poly([(x - w, 16), (x - w * 0.8, top + 2), (x, top), (x - 0.1, 16)], ice[3])
        c.poly([(x + 0.3, 16), (x, top), (x + w * 0.8, top + 2), (x + w, 16)], ice[1])
        c.poly([(x - 0.4, top + 1.6), (x, top), (x + 0.4, top + 1.6)], ice[4])
    return c.image()


def reed(size):
    c = Cutout(size)
    for x, top, lean in ((3, 2, 0.8), (6.5, 0, -0.6), (9.5, 3, 0.7), (12.5, 1, -0.8)):
        blade(c, x, top, LEAF, lean, 1.3)
        for ny in (6, 10, 13):
            c.rect(x - 0.5, ny, x + 0.8, ny + 0.4, LEAF[1])
        blade(c, x, top + 5, LEAF, 3.0 if x < 8 else -3.0, 1.0, 11)
    return c.image()


def cattail(size):
    c = Cutout(size)
    for x, top, lean in ((4.5, 3, 0.5), (10.5, 1, -0.5)):
        c.line((x, 16), (x + lean, top + 4), 0.9, LEAF[2])
        ellipse(c, x + lean, top + 2.4, 1.0, 2.6, BARK[2])
        ellipse(c, x + lean - 0.3, top + 2.0, 0.4, 2.0, BARK[3])
        c.line((x + lean, top - 0.2), (x + lean, top - 1.2), 0.4, BARK[4])
    blade(c, 7.5, 10, LEAF, -1.5, 1.4)
    blade(c, 8, 9, LEAF, 2.0, 1.4)
    return c.image()


def spore_bulb(size):
    c = Cutout(size)
    c.line((8, 16), (8, 8.5), 0.9, VINE[2])
    blade(c, 8, 11, VINE, -3, 1.4, 14)
    ellipse(c, 8, 6, 2.9, 2.9, TEAL[2])
    ellipse(c, 7.4, 5.4, 1.9, 1.9, TEAL[3])
    ellipse(c, 6.9, 4.8, 0.8, 0.8, TEAL[4])
    for x, y in ((4, 3), (12, 4.5), (11.5, 1.5), (5, 8.6)):
        ellipse(c, x, y, 0.35, 0.35, TEAL[4])
    return c.image()


def twigs(c, seed, ramp, thorns=False):
    def branch(x, y, ang, length, depth):
        x1, y1 = x + length * math.cos(ang), y - length * math.sin(ang)
        c.line((x, y), (x1, y1), 0.7 if depth < 2 else 0.9, ramp[1 + (depth % 2) + 1])
        if thorns:
            c.line((x1, y1), (x1 + 0.7, y1 - 0.3), 0.3, SAND[4])
        if depth < 3:
            branch(x1, y1, ang + 0.5 + 0.3 * h(depth, int(x), seed), length * 0.68, depth + 1)
            branch(x1, y1, ang - 0.5 - 0.3 * h(int(y), depth, seed), length * 0.68, depth + 1)
    branch(8, 16, math.pi / 2, 5.5, 0)
    branch(8, 16, math.pi / 2 + 0.7, 4.5, 1)
    branch(8, 16, math.pi / 2 - 0.7, 4.5, 1)


def dry_bush(size, seed=505, thorns=False):
    c = Cutout(size)
    twigs(c, seed, WOOD, thorns)
    return c.image()


def cactus_flower(size):
    c = Cutout(size)
    ember = [(74, 20, 24, 255), (138, 42, 40, 255), (200, 72, 60, 255), (240, 122, 90, 255), (255, 200, 168, 255)]
    head(c, 8, 12, ember, RAMPS["amber"][4], 1.9)
    return c.image()


def lavender(size):
    """Three spikes of small violet buds on thin stems."""
    c = Cutout(size)
    violet = RAMPS["violet"]
    for x, top, lean in ((4, 4, -0.5), (8, 1.5, 0.2), (12, 5, 0.6)):
        stem(c, x, top + 3, lean)
        for i in range(5):
            y = top + i * 1.5
            ellipse(c, x + (i % 2 - 0.5) * 1.4, y, 1.3, 1.1, violet[4 if i < 2 else 3 if i < 4 else 2])
    return c.image()


def leaf_vine(size):
    """Two hanging strands with small leaves."""
    c = Cutout(size)
    for x, sway, end in ((5, 1.2, 16), (11, -1.0, 13)):
        c.line((x, 0), (x + sway, end * 0.5), 0.8, VINE[1])
        c.line((x + sway, end * 0.5), (x, end), 0.8, VINE[1])
        for i in range(int(end / 2.6)):
            y = 1.5 + i * 2.6
            side = 1 if i % 2 else -1
            ellipse(c, x + side * 1.6 + sway * 0.4, y, 1.5, 0.9, VINE[3 if i % 3 else 4])
    return c.image()


def sea_grass(size):
    c = Cutout(size)
    for x, top, sway, shade in ((3, 6, 1.4, 2), (6, 2, -1.6, 3), (9, 4, 1.8, 1), (12, 1, -1.2, 2), (13, 8, 1.0, 3)):
        c.line((x, 16), (x + sway, (16 + top) / 2), 1.1, VINE[shade])
        c.line((x + sway, (16 + top) / 2), (x - sway * 0.5, top), 0.9, VINE[min(shade + 1, 4)])
    return c.image()


def plant_tiles(size):
    ice = [(90, 136, 184, 255), (120, 168, 208, 255), (156, 202, 228, 255), (196, 228, 242, 255), (234, 248, 255, 255)]
    return {
        **{name: bloom(size, *look, UNDER_PETALS) for name, look in BLOOMS.items()},
        "tall_grass": tall_grass(size), "grass_tuft": grass_tuft(size), "fern": fern(size), "glow_fern": fern(size, TEAL),
        "shroom_brown": shroom(size, WOOD, SAND), "shroom_red": shroom(size, EMBER, SAND),
        "shroom_pale": shroom(size, RAMPS["quartz"], SAND), "needle_shrub": needle_shrub(size), "pine_sprout": pine_sprout(size),
        "snow_tuft": snow_tuft(size), "ice_bloom": ice_bloom(size, ice),
        "reed": reed(size), "cattail": cattail(size), "spore_bulb": spore_bulb(size), "dry_bush": dry_bush(size), "thorn_shrub": dry_bush(size, 506, True),
        "dry_tuft": grass_tuft(size, SAND, 508), "cactus_flower": cactus_flower(size),
        "lavender": lavender(size), "leaf_vine": leaf_vine(size), "sea_grass": sea_grass(size),
    }
