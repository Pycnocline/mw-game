"""Looks of the shared factory shell blocks used by every large hall: pale concrete wall panel, dark
flat roof, ribbon window, steel column and roof truss. Calm, large-scale tiles so that walls hundreds of
blocks long read as one surface. Output is deterministic."""
from pack_canvas import Canvas

WALL = ((150, 154, 156), (178, 182, 183), (196, 200, 200), (210, 213, 212))
ROOF = ((34, 37, 42), (46, 50, 56), (58, 63, 70), (72, 78, 86))
FRAME = ((40, 46, 54), (66, 74, 84), (96, 106, 116))
PANE = ((52, 96, 128), (96, 150, 180), (166, 208, 224))
STEEL = ((62, 68, 76), (96, 104, 112), (132, 140, 148), (164, 171, 176))
SHEET = ((128, 56, 44), (150, 70, 54), (118, 50, 40), (86, 36, 32))
WHITE = ((196, 202, 208), (226, 230, 234), (240, 243, 246))
HOT = ((226, 92, 24), (250, 132, 38), (255, 176, 74), (255, 214, 132))
DULL = ((92, 34, 28), (136, 46, 32), (170, 62, 36), (196, 84, 44))
CLEAR = (0, 0, 0, 0)


def wall(size=16):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, WALL[2])
    c.rect(0, 0, 16, 1, WALL[3])
    c.rect(0, 15, 16, 16, WALL[0])
    c.rect(15, 0, 16, 16, WALL[1])
    for x, y in ((2, 2), (13, 2), (2, 13), (13, 13)):
        c.rect(x, y, x + 1, y + 1, WALL[0])
    return c


def roof(size=16):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, ROOF[2])
    for x in (3, 11):
        c.rect(x, 0, x + 1, 16, ROOF[3])
        c.rect(x + 1, 0, x + 2, 16, ROOF[1])
    c.rect(0, 15, 16, 16, ROOF[0])
    return c


def ribbon(size=16):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, FRAME[1])
    c.rect(0, 0, 16, 2, FRAME[2])
    c.rect(0, 14, 16, 16, FRAME[0])
    c.rect(0, 3, 15, 13, PANE[1])
    c.rect(0, 3, 15, 6, PANE[2])
    c.rect(0, 11, 15, 13, PANE[0])
    return c


def column(size=16):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, STEEL[1])
    c.rect(0, 0, 3, 16, STEEL[3])
    c.rect(3, 0, 4, 16, STEEL[0])
    c.rect(12, 0, 13, 16, STEEL[0])
    c.rect(13, 0, 16, 16, STEEL[2])
    for y in (3, 11):
        c.rect(7, y, 9, y + 2, STEEL[3])
    return c


def truss(size=16):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, CLEAR)
    for y in (0, 13):
        c.rect(0, y, 16, y + 3, STEEL[2])
        c.rect(0, y + 2, 16, y + 3, STEEL[0])
    for x in range(10):
        c.rect(x + 1, x + 3, x + 3, x + 4, STEEL[1])
        c.rect(13 - x, x + 3, 15 - x, x + 4, STEEL[1])
    return c


def siding(size=16):
    """Corrugated steel sheet in ox-blood red: the face of heavy works."""
    c = Canvas(size)
    for x in range(0, 16, 4):
        for d, tone in enumerate(SHEET):
            c.rect(x + d, 0, x + d + 1, 16, tone)
    c.rect(0, 15, 16, 16, SHEET[3])
    return c


def curtain(size=16):
    """Glass curtain wall: clear, with one slim mullion and one slim transom, so long walls stay see-through."""
    c = Canvas(size)
    c.rect(0, 0, 16, 16, CLEAR)
    c.rect(0, 0, 1, 16, STEEL[3])
    c.rect(0, 15, 16, 16, STEEL[2])
    return c


def housing(size=16):
    """Smooth white equipment housing with a soft seam."""
    c = Canvas(size)
    c.rect(0, 0, 16, 16, WHITE[1])
    c.rect(0, 0, 16, 1, WHITE[2])
    c.rect(0, 15, 16, 16, WHITE[0])
    c.rect(15, 0, 16, 16, WHITE[0])
    return c


def billet(tones):
    def paint(size=16):
        c = Canvas(size)
        c.rect(0, 0, 16, 16, tones[1])
        c.rect(0, 4, 16, 12, tones[2])
        c.rect(0, 7, 16, 9, tones[3])
        for x, y in ((2, 2), (9, 13), (13, 3), (5, 10), (11, 6)):
            c.rect(x, y, x + 2, y + 1, tones[0])
        return c
    return paint


# key -> (painter, render mode or None). Keys match the shard entries.
FACTORY_SHELL = {"plant_wall": (wall, None), "plant_roof": (roof, None),
                 "plant_window_band": (ribbon, None), "plant_column": (column, None),
                 "plant_truss": (truss, "cutout"), "plant_siding": (siding, None),
                 "plant_glass": (curtain, "translucent"), "plant_housing": (housing, None),
                 "hot_steel": (billet(HOT), None), "cooling_steel": (billet(DULL), None)}
# Light the pack table shows for the glowing billets; mirrors `mw_content::shard_blocks`.
FACTORY_LIGHT = {"hot_steel": {"level": 13, "color": "#ff8a2c"}, "cooling_steel": {"level": 5, "color": "#e0522a"}}


def factory_tiles(size=16):
    """Texture name -> image."""
    return {f"factory_{key}": paint(size).image() for key, (paint, _) in FACTORY_SHELL.items()}


def factory_entry(key):
    """blocks.json entry of a factory shell block, or None for other keys."""
    if key not in FACTORY_SHELL:
        return None
    entry = {"model": "faces", "faces": {"all": f"factory_{key}"}}
    if FACTORY_SHELL[key][1]:
        entry["render"] = FACTORY_SHELL[key][1]
    if entry.get("render") == "translucent":
        entry["inside"] = {"tint": "#eaf6f2"}
    if key in FACTORY_LIGHT:
        entry["light"] = dict(FACTORY_LIGHT[key])
    return entry
