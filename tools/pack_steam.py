"""Steam-age machine skins (tier 0 and 1): riveted brass, dark wood and stone brick.

Later tiers keep the dark technology look; the steam age is the first machine
era, so it reads as hand-built: a brass shell with rivets on a dark wooden
plinth, a large cog or a glowing firebox on the front, and bold outlines. Three
looks cover the steam blocks: engine (cog), boiler (brick firebox) and tank
(banded cylinder). All are drawn in 16 x 16 design units at any tile size."""
import math

from pack_canvas import Canvas
from pack_palette import RAMPS, ramp
from pack_steam_parts import steam_parts

BRASS = ramp("#4a3318", "#7a5a22", "#a8802e", "#d2aa48", "#f2d985")
WOOD, BARK, SLATE, AMBER = RAMPS["wood"], RAMPS["bark"], RAMPS["slate"], RAMPS["amber"]
OUT = (38, 24, 26, 255)
BRICK = ramp("#3a2a2c", "#5c4344", "#7e5e58", "#9c7a6c", "#b89888")

# blocks that take each look; mirrors the steam-age tier 0/1 blocks of the power and industry shards
LOOKS = {
    "steam_engine": ("steam_engine_t0", "steam_engine_t1", "waterwheel_t0", "waterwheel_t1", "hand_crank_t0"),
    "steam_boiler": ("boiler_small_t0", "solar_boiler_t0"),
    "steam_tank": ("steam_tank_t0", "steam_relief_valve_t0", "solar_still_t0", "water_pump_t0"),
}


def _shell(size, plinth=True):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, OUT)
    c.gradient(1, 1, 15, 15, BRASS[3], BRASS[2])
    c.rect(1, 1, 15, 2, BRASS[4])
    c.rect(1, 1, 2, 15, BRASS[4])
    c.rect(14, 2, 15, 15, BRASS[1])
    if plinth:  # dark wooden base with plank seams
        c.rect(1, 12, 15, 15, WOOD[1])
        c.rect(1, 12, 15, 13, WOOD[3])
        for x in (5, 10):
            c.rect(x, 13, x + 1, 15, BARK[1])
    for x, y in ((2.5, 2.5), (12.5, 2.5)):  # rivets: dark seat, bright cap
        c.rect(x, y, x + 1, y + 1, BRASS[0])
        c.rect(x, y, x + 0.5, y + 0.5, BRASS[4])
    return c


def _cog(c, cx, cy, r, teeth=8):
    for i in range(teeth):
        a = 2 * math.pi * i / teeth
        x, y = cx + (r + 0.8) * math.cos(a), cy + (r + 0.8) * math.sin(a)
        c.rect(x - 0.9, y - 0.9, x + 0.9, y + 0.9, OUT)
    c.poly([(cx + (r + 0.8) * math.cos(2 * math.pi * i / 24), cy + (r + 0.8) * math.sin(2 * math.pi * i / 24)) for i in range(24)], OUT)
    c.poly([(cx + r * math.cos(2 * math.pi * i / 24), cy + r * math.sin(2 * math.pi * i / 24)) for i in range(24)], BRASS[2])
    c.poly([(cx - 0.2 + (r - 1.2) * math.cos(2 * math.pi * i / 24), cy - 0.2 + (r - 1.2) * math.sin(2 * math.pi * i / 24)) for i in range(24)], BRASS[3])
    c.rect(cx - 0.5, cy - r + 0.8, cx + 0.5, cy + r - 0.8, BRASS[1])
    c.rect(cx - r + 0.8, cy - 0.5, cx + r - 0.8, cy + 0.5, BRASS[1])
    c.rect(cx - 1, cy - 1, cx + 1, cy + 1, OUT)
    c.rect(cx - 0.5, cy - 0.5, cx + 0.5, cy + 0.5, BRASS[4])


def engine(size):
    front, side, top = _shell(size), _shell(size), _shell(size, False)
    _cog(front, 8, 7, 3.6)
    c = side
    c.rect(4, 4, 12, 5, BRASS[1])  # riveted seam and a pipe stub
    c.rect(4, 5, 12, 6, BRASS[4])
    c.rect(11, 7, 14, 10, OUT)
    c.rect(11.5, 7.5, 13.5, 9.5, BRASS[3])
    t = top
    t.rect(6, 6, 10, 10, OUT)
    t.rect(6.5, 6.5, 9.5, 9.5, SLATE[1])
    t.rect(7, 7, 8, 8, SLATE[3])
    return front, side, top


def boiler(size):
    def brick(plinth=True):
        c = Canvas(size)
        c.rect(0, 0, 16, 16, OUT)
        c.rect(1, 1, 15, 15, BRICK[2])
        for row, y in enumerate((1, 5, 9, 13)):
            c.rect(1, y + 3.5 if y < 13 else 15, 15, y + 4 if y < 13 else 15, BRICK[0])
            off = 0 if row % 2 else 4
            for x in range(1 + off, 15, 8):
                c.rect(x, y, x + 0.5, y + 4, BRICK[0])
        c.rect(1, 1, 15, 2, BRICK[4])
        c.rect(1, 1, 2, 15, BRICK[3])
        c.rect(14, 2, 15, 15, BRICK[1])
        return c
    front, side, top = brick(), brick(), _shell(size, False)
    c = front  # firebox door with a hot glow and brass frame
    c.rect(3, 6, 13, 14, OUT)
    c.rect(4, 7, 12, 13, BRASS[1])
    c.rect(5, 8, 11, 13, AMBER[1])
    c.rect(6, 9, 10, 13, AMBER[3])
    c.rect(7, 11, 9, 13, AMBER[4])
    c.rect(4, 7, 12, 8, BRASS[3])
    c.rect(3, 2.5, 13, 5, BRASS[2])  # brass pressure gauge band
    c.rect(7, 3, 9, 4.5, OUT)
    c.rect(7.5, 3.2, 8.5, 4.2, BRASS[4])
    top.rect(5, 5, 11, 11, OUT)
    top.rect(6, 6, 10, 10, BRASS[1])
    top.rect(7, 7, 9, 9, SLATE[2])
    return front, side, top


def tank(size):
    def banded(plinth=True):
        c = _shell(size, plinth)
        for y in (4, 9):
            c.rect(1, y, 15, y + 1.5, BRASS[1])
            c.rect(1, y, 15, y + 0.5, BRASS[4])
            for x in (3, 7.5, 12):
                c.rect(x, y + 0.2, x + 1, y + 1.2, BRASS[0])
        return c
    front, side, top = banded(), banded(), _shell(size, False)
    front.rect(6, 6.2, 10, 8.4, OUT)  # round sight glass with water level
    front.rect(6.5, 6.6, 9.5, 8, SLATE[0])
    front.rect(6.5, 7.2, 9.5, 8, RAMPS["water"][3])
    top.rect(6, 6, 10, 10, OUT)
    top.rect(7, 7, 9, 9, BRASS[3])
    return front, side, top


DRAWERS = {"steam_engine": engine, "steam_boiler": boiler, "steam_tank": tank}


def steam_tiles(size=16):
    out = {}
    for look, draw in DRAWERS.items():
        for face, c in zip(("front", "side", "top"), draw(size)):
            out[f"{look}_{face}"] = c.image()
    return out


def steam_blocks():
    """blocks.json entries (keys without `base:`) of the steam-age blocks."""
    out = {}
    for look, keys in LOOKS.items():
        for key in keys:
            out[key] = {"feature": "factory", "parts": steam_parts(look), "model": "faces",
                        "faces": {"front": look + "_front", "side": look + "_side", "up": look + "_top", "down": look + "_top"}}
    return out
