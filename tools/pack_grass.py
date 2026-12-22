"""Grass cards: ground cover and two-block plants, drawn for squares of 2x2 blocks.

Like the leaf clumps, a card texture is twice the tile size, so one texel is as
large in the world as on the ground below. A cover sheet holds two strips, each
two blocks wide and one block tall, that the mesher cuts pieces from; a tall
sheet is one plant two blocks high. Blades darken towards the root and end in a
light tip, which reads as depth once many cards overlap. Everything is a cutout:
pixels are fully opaque or fully transparent. Clear pixels still carry the color
of the blades beside them (`filled`): smaller mip levels average them in, and
black there would darken the tips, where most of the gaps are.
"""
import math

from PIL import Image

from pack_biomes import GRASS
from pack_palette import RAMPS, filled, h, muted, ramp

ROOT = 0.4  # how much of its color a blade keeps at the root
TIP = 1.1  # how much brighter a blade's tip is than the rest
SPAN = 32  # design units across a sheet, two blocks of 16
# Ground family: ramp from root to tip, shared with the ground tile where one ramp fits. `meadow` is gray, the client tints it.
COVER = {
    "meadow": ramp("#6e6e6e", "#8c8c8c", "#aaaaaa", "#cacaca", "#ececec"),
    "fresh": GRASS["blossom"],
    "deep": muted(ramp("#304a2e", "#406038", "#547842", "#6c9050", "#8cac66"), 0.8),
    "lush": GRASS["rain"],
    "straw": ramp("#767040", "#949050", "#b2ac66", "#ccc680", "#e4dea0"),
}
# Which family covers a ground block, and how much of it (0 to 1).
GROUNDS = {
    "grass": ("meadow", 0.85), "biome_surface_blossom": ("fresh", 0.85), "biome_surface_birch": ("fresh", 0.7),
    "biome_surface_grove": ("fresh", 0.75), "biome_surface_lavender": ("deep", 0.8),
    "biome_surface_highland": ("deep", 0.65), "biome_surface_redwood": ("deep", 0.6),
    "biome_surface_boreal": ("deep", 0.35), "biome_surface_rain": ("lush", 0.85),
    "biome_surface_wetland": ("lush", 0.7), "biome_surface_golden": ("straw", 0.7),
    "biome_surface_dry_steppe": ("straw", 0.5), "biome_surface_riverbank": ("straw", 0.4),
}
# Families with their own two-block grass; the others show the plant's own sheet.
HIGH = ("fresh", "deep", "straw")
# Plants that stand two blocks high: sheet name and tint.
TALL = {"tall_grass": ("tall_sward", "grass"), "lavender": ("lavender_sward", None), "bloom_pink": ("coral_sward", None)}
HEIGHTS = {"lavender": 1.3, "bloom_pink": 1.45}  # blocks, for plants with their own colors


def _blade(img, x, base, tall, lean, wide, colors, unit, shade=0.0):
    """One blade in design units: a stepped column one or two texels wide with a light tip.

    `shade` moves the whole blade up or down the ramp, so neighbors stay apart."""
    px, rows = img.size[0], max(2, round(tall / unit))
    foot = round(base / unit)
    tip = max(1, rows // 6)
    for i in range(rows):
        t = i / rows
        y = foot - 1 - i
        across = max(1, round(wide * (1.0 if t < 0.6 else 0.5) / unit))
        left = round((x + lean * t * t - wide / 2) / unit)
        tone = 0.5 + t * 2.8 + shade + (1.2 if i >= rows - tip else 0)
        color = _rooted(colors[max(0, min(4, int(tone)))], t)
        if i >= rows - tip:
            color = (*(min(255, round(c * TIP)) for c in color[:3]), 255)
        for col in range(left, left + across):
            if 0 <= col < px and 0 <= y < px:
                img.putpixel((col, y), color)


def _rooted(color, t):
    """Shades a blade color for height `t` (0 root, 1 tip): little light gets down into a tuft."""
    left = ROOT + (1 - ROOT) * min(1, int(t * 10) / 7)
    return (*(round(c * left) for c in color[:3]), 255)


def _tuft(img, middle, base, high, colors, seed, unit):
    """A domed tuft up to 16 units wide around `middle`: the outer blades are lower and fan out,
    broad ones stand behind thin ones."""
    count, blades = 15, []
    for i in range(count):
        side = (i + 0.5) / count * 2 - 1 + (h(i, 0, seed) - 0.5) * 0.12
        broad = h(i, 3, seed)
        tall = high * (0.5 + 0.5 * h(i, 1, seed)) * (1 - 0.45 * side * side)
        wide = 1.6 if broad > 0.7 else 0.9
        lean = side * 2.6 + (h(i, 2, seed) - 0.5) * 2
        blades.append((tall, middle + side * 4.6, lean, wide, 2 * h(i, 4, seed) - 1.1))
    for tall, x, lean, wide, shade in sorted(blades, reverse=True):  # low ones in front
        x = max(middle - 7, min(middle + 7, x))
        lean = max(middle - 7 - x, min(middle + 7 - x, lean))
        _blade(img, x, base, tall, lean, wide, colors, unit, shade)


def cover_sheet(size, colors, seed):
    """Four tufts, one block wide each: two high ones above, two low ones below."""
    img = Image.new("RGBA", (size * 2, size * 2), (0, 0, 0, 0))
    unit = SPAN / img.size[0]
    for i in range(2):
        _tuft(img, 8 + 16 * i, 16, 14.5, colors, seed + i * 7, unit)
        _tuft(img, 8 + 16 * i, 32, 8.0, colors, seed + 31 + i * 7, unit)
    return img


def tall_grass(size, colors):
    """A full tuft two blocks high; the lowest blades fan out at the sides."""
    img = Image.new("RGBA", (size * 2, size * 2), (0, 0, 0, 0))
    unit = SPAN / img.size[0]
    blades = []
    for i in range(32):
        side = (i + 0.5) / 32 * 2 - 1 + (h(i, 0, 911) - 0.5) * 0.1
        tall = 30 * (0.42 + 0.58 * h(i, 1, 911)) * (1 - 0.35 * abs(side) ** 1.5)
        wide = 1.6 if h(i, 3, 911) > 0.65 else 0.9
        blades.append((tall, 16 + side * 10, side * 3.4 + (h(i, 2, 911) - 0.5) * 2.4, wide, 2 * h(i, 4, 911) - 1.1))
    for tall, x, lean, wide, shade in sorted(blades, reverse=True):
        _blade(img, x, SPAN, tall, lean, wide, colors, unit, shade)
    return img


def spikes(size, buds, count=9, full=1.5):
    """Flower spikes above a low green tuft; `full` is how far a spike bulges, in units."""
    img = Image.new("RGBA", (size * 2, size * 2), (0, 0, 0, 0))
    unit, green = SPAN / img.size[0], COVER["deep"]
    for i in range(count):
        x = 5 + i * 22 / (count - 1) + (h(i, 0, 927) - 0.5) * 2
        top, lean = 2 + h(i, 1, 927) * 10, (h(i, 2, 927) - 0.5) * 3
        _blade(img, x, SPAN, SPAN - top - 3, lean, 1.0, green, unit)
        length = 9 + h(i, 3, 927) * 3
        for j in range(int(length / unit)):
            t = j * unit / length  # 0 at the tip
            y = int(top / unit) + j
            half = 0.6 + full * math.sin(min(1, t * 1.25 + 0.12) * math.pi) * (1 if (j * unit) % 3 < 2 else 0.55)
            cx = x + lean * ((SPAN - top - j * unit) / (SPAN - top)) ** 2
            for col in range(math.floor((cx - half) / unit + 0.5), math.floor((cx + half) / unit + 0.5)):
                if 0 <= col < img.size[0] and y < img.size[1]:
                    v = 4 - t * 2.6 + (h(col, y, 929) - 0.5) * 1.4 - (0.5 if (col + 0.5) * unit > cx else 0)
                    img.putpixel((col, y), buds[max(1, min(4, round(v)))])
    for i in range(22):
        x = 4 + i * 1.12
        _blade(img, x, SPAN, 5 + 8 * h(i, 5, 927), (h(i, 6, 927) - 0.5) * 3, 1 + (i % 2), green, unit, h(i, 7, 927) - 0.5)
    return img


def grass_card_tiles(size):
    out = {f"{name}_sward": cover_sheet(size, colors, 901 + i * 5) for i, (name, colors) in enumerate(COVER.items())}
    out[TALL["tall_grass"][0]] = tall_grass(size, COVER["meadow"])
    out |= {f"tall_{name}_sward": tall_grass(size, COVER[name]) for name in HIGH}
    out[TALL["lavender"][0]] = spikes(size, RAMPS["violet"])
    out[TALL["bloom_pink"][0]] = spikes(size, RAMPS["coral"], 7, 2.3)
    return {name: filled(img) for name, img in out.items()}


def add_cover(blocks):
    """Gives grassy grounds their cover sheet and the high plants their tall one."""
    for name, (family, amount) in GROUNDS.items():
        look = {"texture": family + "_sward", "amount": amount}
        if family == "meadow":
            look["tint"] = "grass"
        if family in HIGH:
            look["high"] = {"texture": f"tall_{family}_sward"}
        blocks[name]["cover"] = look
    for name, (sheet, tint) in TALL.items():
        blocks[name]["tall"] = {"texture": sheet, **({"tint": tint, "suits_ground": True} if tint else {"height": HEIGHTS[name]})}
