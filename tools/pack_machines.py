"""Machine casings drawn as clean industrial hardware: flat light-gray panels
with exact bevels, a dark recessed window carrying one crisp glowing symbol,
vent slits and status lights. Every drawer takes a tile size and draws in design
units, so the same art renders at 16, 32, 64 and beyond. The glow color is the
role: amber power, cyan processing, violet storage."""
from pack_canvas import Canvas
from pack_palette import RAMPS

PEARL, HULL, GLOW, VIOLET = RAMPS["pearl"], RAMPS["hull"], RAMPS["glow"], RAMPS["violet"]
AMBER, TEAL, STEEL = RAMPS["amber"], RAMPS["teal"], RAMPS["steel"]
BODY, LIGHT, SHADE, EDGE = PEARL[3], PEARL[4], PEARL[2], PEARL[0]


def casing(size, kind, trim=None):
    """Body with a bright top-left bevel, shaded bottom-right bevel and dark outline."""
    c = Canvas(size)
    c.rect(0, 0, 16, 16, EDGE)
    c.gradient(1, 1, 15, 15, LIGHT if c.hd else BODY, SHADE if c.hd else BODY)
    if not c.hd:
        c.rect(1, 12, 15, 15, SHADE)
    c.rect(1, 1, 15, 2, LIGHT)
    c.rect(1, 1, 2, 15, LIGHT)
    c.rect(1, 14, 15, 15, PEARL[1])
    c.rect(14, 1, 15, 15, PEARL[1])
    if kind == "side":
        for y in (5, 8, 11):  # vent slits
            c.rect(4, y, 12, y + 1, PEARL[1])
            c.rect(4, y + 1, 12, y + 2, LIGHT)
    if kind == "top":
        window(c, 4, 4, 12, 12)
        c.rect(6, 8, 10, 9, PEARL[1])
        c.rect(8, 6, 9, 10, PEARL[1])
    if trim:
        c.rect(3, 12, 13, 13, trim[3])
    return c


def window(c, x0, y0, x1, y1):
    """Recessed dark window: outline, bright lower lip, deep fill."""
    c.rect(x0, y0, x1, y1, HULL[0])
    c.rect(x0, y0, x1, y0 + 1, HULL[2])
    c.rect(x0, y0, x0 + 1, y1, HULL[2])
    c.rect(x0, y1 - 1, x1, y1, HULL[3])
    c.rect(x1 - 1, y0, x1, y1, HULL[3])


def status(c, y, colors, n=3):
    for k in range(n):
        c.rect(4 + 2 * k, y, 5 + 2 * k, y + 1, colors[4] if k == 0 else colors[3])
        c.rect(4 + 2 * k, y + 1, 5 + 2 * k, y + 2, colors[1])


def front_generator(size):
    c = casing(size, "front", AMBER)
    window(c, 3, 3, 13, 11)
    c.poly([(9.6, 3.8), (6.2, 7.6), (8.4, 7.6), (6.0, 10.2), (10.0, 6.4), (7.8, 6.4)], AMBER[4])
    status(c, 12, AMBER)
    c.bloom()
    return c


def front_press(size):
    c = casing(size, "front", GLOW)
    window(c, 3, 3, 13, 11)
    c.rect(5, 4, 11, 5, GLOW[3])
    c.rect(5, 9, 11, 10, GLOW[3])
    c.rect(7, 5, 9, 9, GLOW[2])
    c.rect(7, 6, 9, 8, GLOW[4])
    c.rect(6, 6, 7, 8, GLOW[1])
    c.rect(9, 6, 10, 8, GLOW[1])
    status(c, 12, GLOW)
    c.bloom()
    return c


def front_assembler(size):
    c = casing(size, "front", GLOW)
    window(c, 3, 3, 13, 11)
    c.rect(5, 5, 11, 6, GLOW[1])
    c.rect(5, 8, 11, 9, GLOW[1])
    c.rect(8, 5, 9, 9, GLOW[1])
    for x, y in ((5, 5), (10, 5), (5, 8), (10, 8), (8, 6), (8, 7)):
        c.pixel(x, y, GLOW[4])
    status(c, 12, GLOW)
    c.bloom()
    return c


def front_warehouse(size):
    """A drive bay: dark slots with a lit edge and a violet status light each."""
    c = casing(size, "front", VIOLET)
    for y in (3, 6, 9):
        window(c, 3, y, 13, y + 3)
        c.rect(4, y + 1, 9, y + 2, HULL[1])
        c.pixel(11, y + 1, VIOLET[4] if y != 6 else VIOLET[1])
    c.bloom(0.5)
    return c


def front_crusher(size):
    """Two interlocking toothed jaws in a window, cyan like the other processors."""
    c = casing(size, "front", GLOW)
    window(c, 3, 3, 13, 11)
    c.poly([(4, 4), (12, 4), (11, 5), (10, 4.2), (9, 5.6), (8, 4.2), (7, 5.6), (6, 4.2), (5, 5)], GLOW[3])
    c.poly([(4, 10), (12, 10), (11, 9), (10, 9.8), (9, 8.4), (8, 9.8), (7, 8.4), (6, 9.8), (5, 9)], GLOW[4])
    c.rect(5, 6, 11, 7, GLOW[1])
    status(c, 12, GLOW)
    c.bloom()
    return c


def front_battery(size):
    """Stacked cell bars in a window: full bars glow amber, the rest stay dark."""
    c = casing(size, "front", AMBER)
    window(c, 3, 3, 13, 11)
    for i, y in enumerate((4, 6, 8)):
        c.rect(4, y, 12, y + 1, AMBER[4] if i < 2 else HULL[2])
        c.rect(4, y + 1, 12, y + 2, AMBER[2] if i < 2 else HULL[1])
    c.rect(6, 2, 10, 3, STEEL[3])  # terminal on the lid edge
    status(c, 12, AMBER)
    c.bloom()
    return c


def front_lathe(size):
    """A chuck ring on the left, a cutter bar and a spark on the right."""
    c = casing(size, "front", GLOW)
    window(c, 3, 3, 13, 11)
    c.poly([(5, 5.5), (7, 5), (8, 6.5), (8, 8.5), (7, 10), (5, 9.5), (4, 8)], GLOW[2])
    c.poly([(5.5, 6.5), (6.5, 6.2), (7, 7), (6.8, 8.2), (5.8, 8.4), (5.2, 7.5)], HULL[0])
    c.rect(8, 7, 12, 8, GLOW[3])
    c.rect(11, 5, 12, 7, GLOW[4])
    c.pixel(10, 9, GLOW[4])
    c.pixel(11, 9, GLOW[3])
    status(c, 12, GLOW)
    c.bloom()
    return c


def front_wire_drawer(size):
    """A spool of stock feeding a thread through a die plate."""
    c = casing(size, "front", GLOW)
    window(c, 3, 3, 13, 11)
    c.poly([(4, 5.5), (7, 5.5), (7, 9.5), (4, 9.5)], GLOW[1])
    for y in (6, 7, 8):
        c.rect(4.5, y, 6.5, y + 0.5, GLOW[3])
    c.rect(7, 7, 12, 7.5, GLOW[4])
    c.rect(9, 5, 10, 10, GLOW[2])
    c.pixel(9, 7, HULL[0])
    status(c, 12, GLOW)
    c.bloom()
    return c


def front_former(size):
    """A bent bracket between two plates: a bar being shaped around a curve."""
    c = casing(size, "front", GLOW)
    window(c, 3, 3, 13, 11)
    c.rect(4, 4.5, 12, 5.5, GLOW[2])
    c.rect(4, 9.5, 12, 10.5, GLOW[2])
    c.poly([(8, 5.5), (10.5, 6.2), (11.5, 7.5), (10.5, 8.8), (8, 9.5), (8, 8.5), (9.5, 8), (9.8, 7.5), (9.5, 7), (8, 6.5)], GLOW[4])
    c.rect(5, 7, 8, 8, GLOW[3])
    status(c, 12, GLOW)
    c.bloom()
    return c


WATER = RAMPS["water"]


def _bubbles(c, pts, ramp):
    for x, y in pts:
        c.rect(x, y, x + 1, y + 1, ramp[4])
        c.rect(x, y + 1, x + 1, y + 2, ramp[2])


def front_water_pump(size):
    """An intake pipe dipping into rippling water with a pump wheel above."""
    c = casing(size, "front", TEAL)
    window(c, 3, 3, 13, 11)
    c.rect(7, 4, 9, 8, TEAL[3])  # intake pipe
    c.rect(6, 4, 10, 5, TEAL[4])
    for y, w in ((8.5, 3), (9.5, 4), (10, 4.5)):
        c.rect(8 - w, y, 8 + w, y + 0.5, WATER[3 if y < 9 else 2])  # ripples
    c.pixel(5, 6, WATER[4])
    c.pixel(11, 7, WATER[4])
    status(c, 12, TEAL)
    c.bloom()
    return c


def front_electrolyzer(size):
    """Two electrode rods in a vat, bubbles rising off each."""
    c = casing(size, "front", GLOW)
    window(c, 3, 3, 13, 11)
    c.rect(5, 5, 6, 10, AMBER[3])
    c.rect(10, 5, 11, 10, GLOW[3])
    c.rect(4, 9, 12, 10, WATER[1])
    _bubbles(c, ((6.5, 6), (7.5, 4.5), (8.5, 6.5), (9, 5)), GLOW)
    status(c, 12, GLOW)
    c.bloom()
    return c


def front_still(size):
    """A column with trays and a draw-off pipe on the right."""
    c = casing(size, "front", AMBER)
    window(c, 3, 3, 13, 11)
    c.rect(6, 4, 9, 10, STEEL[3])
    c.rect(6, 4, 7, 10, STEEL[4])
    for y in (5.5, 7, 8.5):
        c.rect(6, y, 9, y + 0.5, HULL[1])
    c.rect(9, 6, 12, 6.5, AMBER[3])
    c.rect(11.5, 6, 12, 9, AMBER[2])
    status(c, 12, AMBER)
    c.bloom()
    return c


def side_port(size, trim):
    """A side face with a fluid port: a dark ring and a collar in the trim color."""
    c = casing(size, "side", trim)
    c.rect(5, 5, 11, 11, HULL[0])
    c.rect(6, 6, 10, 10, trim[2])
    c.rect(7, 7, 9, 9, HULL[0])
    return c


def plate(size):
    c = casing(size, "top")
    c.line((3, 3), (13, 13), 1, PEARL[1])
    c.line((4, 3), (13, 12), 1, LIGHT)
    return c


FLUID_PORTS = {"water_pump_t1", "electrolyzer_t1", "still_t1"}  # sides show a fluid port


def machine_tiles(size=16):
    fronts = {
        "generator": (front_generator, AMBER), "press": (front_press, GLOW),
        "assembler": (front_assembler, GLOW), "warehouse": (front_warehouse, VIOLET),
        "crusher": (front_crusher, GLOW), "battery": (front_battery, AMBER),
        "lathe_t1": (front_lathe, GLOW), "wire_drawer_t1": (front_wire_drawer, GLOW),
        "former_t1": (front_former, GLOW),
        "water_pump_t1": (front_water_pump, TEAL), "electrolyzer_t1": (front_electrolyzer, GLOW),
        "still_t1": (front_still, AMBER),
    }
    tiles = {}
    for name, (front, trim) in fronts.items():
        tiles[name + "_front"] = front(size).image()
        tiles[name + "_side"] = (side_port(size, trim) if name in FLUID_PORTS else casing(size, "side", trim)).image()
        tiles[name + "_top"] = casing(size, "top").image()
    tiles["plate"] = plate(size).image()
    return tiles
