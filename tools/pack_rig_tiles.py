"""Shared material tiles of the machine rigs.

Every tile has a one-pixel lit edge at the top and left and a dark one at the bottom
and right. The mesher samples a face from both ends inward, so a face of any size
keeps its own bevel and all machines can share this one small set."""
import random

from PIL import Image

from pack_palette import RAMPS, h, ramp

R = RAMPS
MACHINE = ramp("#1f3a34", "#2c5046", "#3b6858", "#4f836d", "#72a68a")
REDPAINT = ramp("#4a1a1c", "#6f2624", "#96352c", "#b84a38", "#dc7455")
CAST = ramp("#23262e", "#30343e", "#3f4450", "#525866", "#737a8a")
STEEL = ramp("#3c4350", "#596272", "#7a8494", "#9aa4b2", "#c6ced8")
BRASS = ramp("#5a3d18", "#8a6426", "#b98c36", "#dcb557", "#f7e096")
BRONZE = ramp("#4a2c1a", "#744625", "#9c6434", "#c0864a", "#e4b476")
BRICK = ramp("#4b2620", "#74382a", "#96503a", "#b26a4c", "#cf8d69")
WHITE = ramp("#7d8794", "#a5aeba", "#c4cbd4", "#dbe0e6", "#f6f8fa")
GRAY = ramp("#4d5563", "#6b7483", "#87909f", "#a3abb8", "#c8cfd8")
BLACK = ramp("#14161b", "#1d2027", "#282c35", "#373c47", "#535a68")
CANVAS = ramp("#96794a", "#bf9f68", "#dcc08a", "#ecd7a8", "#f8ebca")
LEATHER = ramp("#3a2219", "#573426", "#744a34", "#906246", "#b3855f")


def _base(r, seed, rough=0.5, mid=2):
    """Bevelled plate with a little grain; `rough` is how much the grain shows."""
    im = Image.new("RGBA", (16, 16))
    for y in range(16):
        for x in range(16):
            n = h(x, y, seed)
            c = r[mid]
            if n > 1 - 0.16 * rough:
                c = _mix(r[mid], r[mid + 1], 0.45)
            elif n < 0.16 * rough:
                c = _mix(r[mid], r[mid - 1], 0.45)
            if x == 15 or y == 15:
                c = r[mid - 1]
            if x == 0 or y == 0:
                c = r[mid + 1]
            if (x, y) == (0, 0):
                c = r[min(4, mid + 2)]
            if (x, y) == (15, 15):
                c = r[max(0, mid - 2)]
            im.putpixel((x, y), c)
    return im


def _mix(a, b, t):
    return tuple(round(p + (q - p) * t) for p, q in zip(a, b))


def _rect(im, x0, y0, x1, y1, c):
    for y in range(y0, y1):
        for x in range(x0, x1):
            im.putpixel((x, y), c)


def _rivets(im, r):
    for x, y in ((2, 2), (13, 2), (2, 13), (13, 13)):
        im.putpixel((x, y), r[4])
        im.putpixel((min(15, x + 1), min(15, y + 1)), r[0])
    return im


def _brick(r, seed):
    im = Image.new("RGBA", (16, 16), r[0])
    for row in range(4):
        shift = 0 if row % 2 else 4
        for x in range(16):
            for y in range(3):
                bx = (x + shift) % 8
                if bx == 7:
                    continue
                tone = h((x + shift) // 8, row, seed)
                c = _mix(r[2], r[3] if tone > .5 else r[1], abs(tone - .5))
                if y == 0:
                    c = _mix(c, r[4], .4)
                im.putpixel((x, row * 4 + y), c)
    return im


def _timber(r, seed):
    im = Image.new("RGBA", (16, 16))
    for y in range(16):
        for x in range(16):
            grain = h(x // 5, y, seed)
            c = _mix(r[2], r[1] if grain < .4 else r[3], .55 * abs(grain - .5) * 2)
            im.putpixel((x, y), r[3] if y == 0 or x == 0 else r[1] if y == 15 or x == 15 else c)
    return im


def _stripes(a, b, step=2, across=False):
    im = Image.new("RGBA", (16, 16))
    for y in range(16):
        for x in range(16):
            k = (y if across else x) % (step * 2)
            im.putpixel((x, y), (a[3] if k == 0 else a[2]) if k < step else b[1])
    return im


def _hazard():
    im = Image.new("RGBA", (16, 16))
    for y in range(16):
        for x in range(16):
            im.putpixel((x, y), R["amber"][3] if (x + y) % 8 < 4 else BLACK[1])
    return im


def _glow(colors, seed):
    """Hot surface: brightest in the middle, flecked toward the rim."""
    im = Image.new("RGBA", (16, 16))
    for y in range(16):
        for x in range(16):
            n = h(x // 2, y // 2, seed)
            im.putpixel((x, y), colors[min(len(colors) - 1, int(n * len(colors)))])
    return im


def _flat(c, edge=None):
    im = Image.new("RGBA", (16, 16), c)
    if edge:
        for k in range(16):
            for p in ((k, 0), (0, k)):
                im.putpixel(p, edge)
    return im


def _gauge():
    im = Image.new("RGBA", (16, 16), WHITE[3])
    for k, c in ((3, BLACK[1]), (12, R["crystal"][3])):
        _rect(im, k, 7, k + 1, 9, c)
    for p in ((8, 3), (5, 4), (11, 4), (4, 6), (11, 6)):
        im.putpixel(p, BLACK[1])
    for k in range(16):
        for p in ((k, 0), (k, 1), (0, k)):
            im.putpixel(p, BRASS[3])
    return im


def _vent(r):
    im = _base(r, 40)
    for y in range(3, 14, 3):
        _rect(im, 2, y, 14, y + 1, r[0])
        _rect(im, 2, y + 1, 14, y + 2, r[3])
    return im


def _screen():
    g = R["glow"]
    im = Image.new("RGBA", (16, 16), R["hull"][0])
    for x, top in ((2, 9), (4, 6), (6, 8), (8, 4), (10, 5), (12, 3)):
        _rect(im, x, top, x + 1, 13, g[3])
    _rect(im, 2, 13, 14, 14, g[2])
    return im


def _board():
    im = _base(ramp("#0f3a2a", "#17533a", "#1f7050", "#2f9068", "#58b98c"), 51)
    rnd = random.Random(5)
    for _ in range(9):
        x, y = rnd.randrange(1, 14), rnd.randrange(1, 14)
        im.putpixel((x, y), R["gold"][3])
        im.putpixel((x + 1, y), R["gold"][2])
    return im


# glowing tiles are drawn brighter than white by the renderer, so they start from the dark end
FIRE = [R["amber"][k] for k in (0, 1, 1, 2, 3)]
HOT = [R["amber"][k] for k in (1, 1, 2)]


def tiles():
    """Every rig tile by name."""
    out = {
        "brick": _brick(BRICK, 3), "stone": _brick(R["slate"], 4), "timber": _timber(R["wood"], 5),
        "darkwood": _timber(R["bark"], 6), "leather": _stripes(LEATHER, LEATHER, 2, True),
        "bronze": _base(BRONZE, 7), "copper": _base(R["copper"], 8), "brass": _base(BRASS, 9),
        "cast": _base(CAST, 10, 1), "cast_rivet": _rivets(_base(CAST, 10, 1), CAST),
        "steel": _base(STEEL, 11), "steel_rivet": _rivets(_base(STEEL, 11), STEEL),
        "bright": _base(STEEL, 12, .4, 3), "green": _base(MACHINE, 13, .6),
        "green_rivet": _rivets(_base(MACHINE, 13, .6), MACHINE), "red": _base(REDPAINT, 14, .6),
        "white": _base(WHITE, 15, .25), "gray": _base(GRAY, 16, .3), "graphite": _base(BLACK, 17, .5),
        "vent": _vent(CAST), "vent_white": _vent(WHITE), "coil": _stripes(R["copper"], BRONZE, 1),
        "coil_across": _stripes(R["copper"], BRONZE, 1, True), "thread": _stripes(STEEL, CAST, 1),
        "canvas": _base(CANVAS, 29, 1.2),
        "belt": _base(BLACK, 18, .8, 1), "hazard": _hazard(), "soot": _base(R["coal"], 19, 1, 1),
        "gauge": _gauge(), "screen": _screen(), "board": _board(),
        "fire": _glow(FIRE, 20), "hot": _glow(HOT, 21), "ember": _glow([R["amber"][0], R["amber"][1], R["coal"][1]], 22),
        "dull": _glow([R["amber"][0], R["amber"][1], R["amber"][1]], 28),
        "spark": _flat(R["amber"][2]), "cyan": _flat(R["glow"][1], R["glow"][2]),
        "violet": _flat(R["violet"][1], R["violet"][2]), "light": _flat(WHITE[4]),
        "lamp_green": _flat(R["tubegreen"][1], R["tubegreen"][2]),
        "lamp_amber": _flat(R["amber"][1], R["amber"][2]), "lamp_red": _flat(R["crystal"][1], R["crystal"][2]),
        "ore": _base(R["iron"], 23, 2), "ingot": _base(R["tin"], 24, .3, 3), "puff": _flat((238, 240, 244, 255)),
        "smoke": _base(R["coal"], 25, 1, 3), "ceramic": _base(R["quartz"], 26, .2, 3),
        "water": _base(ramp("#1d4a63", "#2a6580", "#3a809a", "#55a0b5", "#8cc8d4"), 30, .6, 3),
        "slurry": _base(ramp("#3a2b20", "#523d2c", "#6b513a", "#836648", "#a08260"), 31, .8, 2),
        "froth": _base(ramp("#8d9088", "#a9ada2", "#c2c6ba", "#d8dbd0", "#eef0e8"), 32, 1.4),
        "void": _base(R["violet"], 27, .5, 1),
    }
    return {"rig_" + k: v for k, v in out.items()}
