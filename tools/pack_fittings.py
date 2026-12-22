"""Tiles of doors, furniture, lamps and other fittings.

Box models show the part of a tile their face covers, so door and board tiles are drawn
for a full 16x16 face and small parts use plain material tiles. All are 16-native."""
import pack_masonry as m
from pack_chests import mix, rim
from pack_palette import RAMPS, TILE, centered, h, pick, ramp
from pack_terrain import plank_color

WOOD, STEEL, GOLD = RAMPS["wood"], RAMPS["steel"], RAMPS["gold"]
DARKWOOD = ramp("#33211f", "#4a2f27", "#5f3e30", "#76503b", "#8e6549")
CLOTH = ramp("#4a1420", "#74202e", "#9c2e3a", "#be4a4c", "#de7a6e")
LINEN = ramp("#9a8f80", "#bdb2a0", "#d8cebc", "#eae2d2", "#faf6ea")
PAPER = ramp("#a89a7c", "#c8bb9a", "#e2d7b8", "#f0e8d0", "#fbf7e8")
TERRACOTTA = ramp("#5c2c1e", "#82402a", "#a65638", "#c4704c", "#de9068")
TITAN = ramp("#3e3a52", "#5c5876", "#7e7a9a", "#a4a0be", "#cac8de")
WAX = ramp("#b09a74", "#cfbd98", "#e6d8b8", "#f4ecd6", "#fffbee")
OFF = ramp("#2e3440", "#424a5a", "#5a6476", "#768294", "#98a4b4")
METALS = {"iron": RAMPS["tin"], "steel": STEEL, "titanium": TITAN}


def _stile(x, y, inner):
    """A framed wooden leaf: stiles and rails around whatever `inner` draws."""
    if x < 2 or x > 13 or y < 2 or y > 13:
        across = y < 2 or y > 13
        return rim(pick(WOOD, 0.45 + centered(h(x // 3 if across else x, y if across else y // 3, 1101), 0.25)), x, y, 0, 0, 16, 16)
    if x in (2, 13) or y in (2, 13):
        return pick(WOOD, 0.05)
    return inner(x, y)


def _upright(colors, x, y, seed, width=3):
    """Vertical boards."""
    if x % width == width - 1:
        return pick(colors, 0.12)
    return pick(colors, 0.55 + centered(h(x // width, 0, seed), 0.2) + centered(h(x, y // 4, seed + 1), 0.25))


def _louver(x, y):
    return pick(WOOD, (0.8, 0.55, 0.12)[y % 3] + centered(h(x // 4, y, 1103), 0.16) * (y % 3 < 2))


def _lattice(x, y):
    if x in (7, 8) or y in (5, 10):
        return pick(DARKWOOD, 0.6)
    return pick(PAPER, 0.72 + centered(h(x, y, 1105), 0.14))


def _panes(x, y):
    """Four window panes behind a cross bar."""
    if x in (7, 8) or y in (7, 8):
        return pick(WOOD, 0.4)
    return pick(RAMPS["glass"], 0.55 + (0.35 if (x + y) % 9 < 2 else 0))


def _oak_lower(x, y):
    panel = 4 <= x <= 11 and 4 <= y <= 11
    c = pick(WOOD, 0.5 + centered(h(x, y // 4, 1107), 0.24))
    return rim(mix(c, m.DARK, 0.12), x, y, 4, 4, 12, 12) if panel else c


def _steel_door(x, y):
    if 4 <= x < 12 and 3 <= y < 6:
        return pick(RAMPS["glass"], 0.35 + (0.4 if (x + y) % 7 < 2 else 0))
    if x in (3, 12) and 2 <= y < 7 or y in (2, 6) and 3 <= x < 13:
        return pick(STEEL, 0.1)
    if y in (9, 12) and 2 <= x < 14:
        return pick(STEEL, 0.25)
    return m.rim(pick(STEEL, 0.6 + centered(h(x // 3, y, 1109), 0.2)), x, y, 0, 0, 16, 16)


def _hazard(x, y):
    return pick(GOLD if (x + y) % 6 < 3 else RAMPS["coal"], 0.55)


def _airlock(x, y):
    if x in (7, 8):
        return pick(STEEL, 0.05)
    if y < 3 or y > 12:
        return _hazard(x, y)
    return m.rim(pick(RAMPS["tin"], 0.55 + centered(h(x // 3, y, 1111), 0.2)), x, y, 0 if x < 7 else 9, 3, 7 if x < 7 else 16, 13)


def _keyhole(x, y):
    if (x - 7.5) ** 2 + (y - 6.5) ** 2 < 5 or x in (7, 8) and 7 <= y < 12:
        return RAMPS["coal"][0]
    if (x - 7.5) ** 2 + (y - 7.5) ** 2 < 26:
        return pick(GOLD, 0.6 + centered(h(x, y, 1113), 0.2))
    return _steel_door(x, 14 if y > 8 else 0)


def _folds(colors, seed):
    fold = (0.3, 0.55, 0.8, 0.6)
    return lambda x, y: pick(colors, fold[x % 4] + centered(h(x, y // 3, seed), 0.14) - (0.2 if y > 14 else 0))


def _blanket(x, y):
    """A teal quilt: diamond stitching with a mustard knot where the seams cross."""
    down, up = (x + y) % 8 == 0, (x - y) % 8 == 0
    if down and up:
        return pick(RAMPS["gold"], 0.6)
    teal = RAMPS["teal"]
    if down or up:
        return pick(teal, 0.22)
    return pick(teal, 0.55 + centered(h(x, y, 1115), 0.16))


def _cabinet(x, y):
    if x in (7, 8):
        return pick(WOOD, 0.08) if x == 7 else pick(WOOD, 0.3)
    left = x < 7
    c = pick(WOOD, 0.52 + centered(h(x, y // 4, 1117), 0.24))
    if x in (6, 9) and y in (7, 8):
        return pick(GOLD, 0.7)
    return rim(c, x, y, 1 if left else 9, 1, 7 if left else 15, 15)


def _landscape(x, y):
    """A small painting: evening hills under a low sun."""
    if x < 3 or x > 12 or y < 4 or y > 11:
        return rim(pick(GOLD, 0.45), x, y, 2, 3, 14, 13)
    if (x - 9) ** 2 + (y - 6) ** 2 < 3:
        return RAMPS["amber"][4]
    ridge = 9 - (x % 5 > 1) - (x > 8)
    return pick(RAMPS["leaf"], 0.5 if (x + y) % 3 else 0.3) if y >= ridge else pick(RAMPS["copper"], 0.95 - (y - 4) * 0.08)


def _chart(x, y):
    if x < 3 or x > 12 or y < 4 or y > 11:
        return rim(pick(DARKWOOD, 0.6), x, y, 2, 3, 14, 13)
    if (x, y) in ((5, 9), (6, 8), (7, 8), (8, 7), (9, 6)):
        return CLOTH[2]
    return pick(RAMPS["water"] if h(x // 3, y // 3, 1119) > 0.6 else PAPER, 0.6 + centered(h(x, y, 1121), 0.2))


def _empty_frame(x, y):
    if x < 4 or x > 11 or y < 5 or y > 10:
        return rim(pick(WOOD, 0.45), x, y, 2, 3, 14, 13)
    return pick(DARKWOOD, 0.35 + centered(h(x, y, 1123), 0.2))


def _plaque(x, y):
    if 5 <= x <= 10 and 5 <= y <= 9 and (x + y) % 2 == 0:
        return GOLD[4]
    return rim(pick(GOLD, 0.5 + centered(h(x // 2, y, 1125), 0.16)), x, y, 2, 3, 14, 13)


def _notes(x, y):
    """A cork board with three pinned notes."""
    for x0, y0, x1, y1 in ((2, 3, 7, 8), (9, 2, 14, 9), (4, 10, 11, 14)):
        if x0 <= x < x1 and y0 <= y < y1:
            if y == y0 and x == (x0 + x1) // 2:
                return CLOTH[3]
            return pick(PAPER, 0.35 if (y - y0) % 2 == 0 and y > y0 and x0 < x < x1 - 1 else 0.8)
    return _stile(x, y, lambda a, b: pick(RAMPS["copper"], 0.5 + centered(h(a, b, 1127), 0.3)))


def _drawers(rows, columns):
    """The front of a drawer block with `rows` x `columns` boxes."""
    height, width = 14 // rows, 14 // columns

    def color(x, y):
        if x in (0, 15) or y in (0, 15):
            return pick(DARKWOOD, 0.55)
        a, b = (x - 1) % width, (y - 1) % height
        if a in (width // 2 - 1, width // 2) and b == height // 2:
            return pick(STEEL, 0.85)
        c = pick(WOOD, 0.55 + centered(h(x // 4, y, 1129), 0.2))
        return rim(c, a, b, 0, 0, width, height)
    return color


def _safe(x, y):
    d = (x - 7.5) ** 2 + (y - 7.5) ** 2
    if d < 14:
        return pick(GOLD, 0.75) if d < 2 or x in (7, 8) and y < 7 else pick(STEEL, 0.75 if d < 8 else 0.1)
    return m.rim(pick(RAMPS["hull"], 0.7 + centered(h(x // 3, y, 1131), 0.18)), x, y, 1, 1, 15, 15)


def _target(x, y):
    d = int(((x - 7.5) ** 2 + (y - 7.5) ** 2) ** 0.5)
    return pick(CLOTH if d // 2 % 2 == 0 else LINEN, 0.6 + centered(h(x, y, 1133), 0.2)) if d < 8 else pick(RAMPS["sand"], 0.55 + centered(h(x, y, 1134), 0.3))


def _burlap(x, y):
    return pick(RAMPS["sand"], 0.42 + (0.16 if (x + y) % 2 else 0) + centered(h(x, y, 1135), 0.2))


def _warning(x, y):
    """Black exclamation mark on a yellow triangle."""
    if y > 13 or abs(x - 7.5) > (y - 1) * 0.55:
        return pick(STEEL, 0.4)
    return RAMPS["coal"][0] if x in (7, 8) and (5 <= y < 10 or 11 <= y < 13) else pick(GOLD, 0.7)


def _basin(x, y):
    if 3 <= x < 13 and 3 <= y < 13:
        return pick(RAMPS["water"], 0.6 + centered(h(x // 2, y, 1137), 0.3))
    return rim(pick(RAMPS["tin"], 0.7), x, y, 0, 0, 16, 16)


def _plain(colors, seed, v=0.55):
    return lambda x, y: pick(colors, v + centered(h(x, y, seed), 0.24))


def _glow(colors):
    return lambda x, y: pick(colors, 0.99 - max(abs(x - 7.5), abs(y - 7.5)) * 0.05)


def fitting_tiles():
    colors = {
        "door_wood_leaf": lambda x, y: _stile(x, y, lambda a, b: _upright(WOOD, a, b, 1141)),
        "door_steel_leaf": _steel_door, "door_oak_lower": lambda x, y: _stile(x, y, _oak_lower),
        "door_oak_upper": lambda x, y: _stile(x, y, _panes), "door_airlock": _airlock, "door_lock": _keyhole,
        "hatch_wood": lambda x, y: _stile(x, y, lambda a, b: _upright(DARKWOOD, a, b, 1143, 4)),
        "door_paper": lambda x, y: _stile(x, y, _lattice), "louver": _louver,
        "curtain_cloth": _folds(CLOTH, 1145), "blanket": _blanket, "linen": _plain(LINEN, 1147, 0.7),
        "table_top": lambda x, y: rim(plank_color(WOOD, x, y, 1149), x, y, 0, 0, 16, 16),
        "dark_wood": _plain(DARKWOOD, 1151), "cabinet_front": _cabinet, "painting": _landscape,
        "map_chart": _chart, "empty_frame": _empty_frame, "gold_plaque": _plaque, "notice_board": _notes,
        "drawer_front_1": _drawers(1, 1), "drawer_front_2": _drawers(2, 1), "drawer_front_4": _drawers(2, 2),
        "safe_front": _safe, "target": _target, "burlap": _burlap, "warning_sign": _warning, "sink_top": _basin,
        "terracotta": _plain(TERRACOTTA, 1153), "wax": _plain(WAX, 1155, 0.75), "gold_bar": _plain(GOLD, 1157),
        "wire_strip": lambda x, y: pick(RAMPS["copper"], 0.75 if 7 <= x <= 8 or 7 <= y <= 8 else 0.45),
        "lamp_glow": _glow(RAMPS["amber"]), "lamp_white": _glow(RAMPS["glass"]), "lamp_red": _glow(RAMPS["crystal"]),
        "lamp_grow": _glow(RAMPS["violet"]), "lamp_green": _glow(RAMPS["tubegreen"]), "lamp_off": _plain(OFF, 1159),
        "hazard": _hazard,
    }
    out = {name: m.tile(color) for name, color in colors.items()}
    for i, (name, r) in enumerate(METALS.items()):
        out["grate_" + name], out["bar_" + name] = m.grate(r, 1161 + i * 2), m.tile(_plain(r, 1171 + i))
    assert all(img.width == TILE for img in out.values())
    return out
