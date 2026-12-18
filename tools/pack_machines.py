"""Machine casings drawn as clean industrial hardware: flat light-gray panels
with exact bevels, a dark recessed window carrying one crisp glowing symbol,
vent slits and status lights. No noise or dithering anywhere. The glow color is
the role: amber power, cyan processing, violet storage."""
from pack_palette import RAMPS, TILE, new_tile

PEARL, HULL, GLOW, VIOLET = RAMPS["pearl"], RAMPS["hull"], RAMPS["glow"], RAMPS["violet"]
AMBER, TEAL, STEEL = RAMPS["amber"], RAMPS["teal"], RAMPS["steel"]
BODY, LIGHT, SHADE, EDGE = PEARL[3], PEARL[4], PEARL[2], PEARL[0]


def rect(img, x0, y0, x1, y1, color):
    for y in range(y0, y1):
        for x in range(x0, x1):
            img.putpixel((x, y), color)


def casing(seed, kind, trim=None):
    """Flat body, bright top-left bevel, shaded bottom-right bevel, dark outline."""
    img = new_tile()
    rect(img, 0, 0, TILE, TILE, BODY)
    rect(img, 1, TILE - 4, TILE - 1, TILE - 1, SHADE)  # smooth step shading, low third
    for i in range(TILE):
        img.putpixel((i, 0), EDGE)
        img.putpixel((i, TILE - 1), EDGE)
        img.putpixel((0, i), EDGE)
        img.putpixel((TILE - 1, i), EDGE)
    for i in range(1, TILE - 1):
        img.putpixel((i, 1), LIGHT)
        img.putpixel((1, i), LIGHT)
        img.putpixel((i, TILE - 2), PEARL[1])
        img.putpixel((TILE - 2, i), PEARL[1])
    for p in ((0, 0), (TILE - 1, 0), (0, TILE - 1), (TILE - 1, TILE - 1)):
        img.putpixel(p, EDGE)
    if kind == "side":
        for y in (5, 8, 11):  # vent slits
            for x in range(4, TILE - 4):
                img.putpixel((x, y), PEARL[1])
                img.putpixel((x, y + 1), LIGHT)
    if kind == "top":
        window(img, 4, 4, 12, 12)
        for k in range(6, 10):
            img.putpixel((k, 8), PEARL[1])
            img.putpixel((8, k), PEARL[1])
    if trim:
        rect(img, 3, TILE - 4, TILE - 3, TILE - 3, trim[3])
    return img


def window(img, x0, y0, x1, y1):
    """Recessed dark window: outline, bright lower lip, deep fill."""
    rect(img, x0, y0, x1, y1, HULL[0])
    for x in range(x0, x1):
        img.putpixel((x, y0), HULL[2])
        img.putpixel((x, y1 - 1), HULL[3])
    for y in range(y0, y1):
        img.putpixel((x0, y), HULL[2])
        img.putpixel((x1 - 1, y), HULL[3])


def line(img, pts, color):
    for p in pts:
        img.putpixel(p, color)


def status(img, y, colors, n=3):
    for k in range(n):
        img.putpixel((4 + 2 * k, y), colors[4] if k == 0 else colors[3])
        img.putpixel((4 + 2 * k, y + 1), colors[1])


def front_generator():
    img = casing(0, "front", AMBER)
    window(img, 3, 3, 13, 11)
    bolt = [(9, 4), (8, 5), (7, 6), (7, 7), (8, 7), (6, 8), (5, 9), (6, 9)]
    line(img, bolt, AMBER[4])
    line(img, [(8, 4), (7, 5), (6, 6), (6, 7), (7, 8)], AMBER[2])
    status(img, 12, AMBER)
    return img


def front_press():
    img = casing(0, "front", GLOW)
    window(img, 3, 3, 13, 11)
    for x in range(5, 11):
        img.putpixel((x, 4), GLOW[3])
        img.putpixel((x, 9), GLOW[3])
    for x in range(7, 9):
        for y in range(5, 9):
            img.putpixel((x, y), GLOW[4] if y in (6, 7) else GLOW[2])
    line(img, [(6, 6), (9, 6), (6, 7), (9, 7)], GLOW[1])
    status(img, 12, GLOW)
    return img


def front_assembler():
    img = casing(0, "front", GLOW)
    window(img, 3, 3, 13, 11)
    for x in range(5, 11):
        img.putpixel((x, 5), GLOW[1])
        img.putpixel((x, 8), GLOW[1])
    for y in range(5, 9):
        img.putpixel((8, y), GLOW[1])
    line(img, [(5, 5), (10, 5), (5, 8), (10, 8), (8, 6), (8, 7)], GLOW[4])
    status(img, 12, GLOW)
    return img


def front_warehouse():
    """A drive bay: dark slots with a lit edge and a violet status light each."""
    img = casing(0, "front", VIOLET)
    for y in (3, 6, 9):
        window(img, 3, y, 13, y + 3)
        for x in range(4, 9):
            img.putpixel((x, y + 1), HULL[1])
        img.putpixel((11, y + 1), VIOLET[4] if y != 6 else VIOLET[1])
    return img


def plate():
    img = casing(0, "top")
    for i in range(3, TILE - 3):
        img.putpixel((i, i), PEARL[1])
        img.putpixel((i + 1, i), LIGHT)
    return img


def machine_tiles():
    fronts = {
        "generator": (front_generator(), AMBER), "press": (front_press(), GLOW),
        "assembler": (front_assembler(), GLOW), "warehouse": (front_warehouse(), VIOLET),
    }
    tiles = {}
    for name, (front, trim) in fronts.items():
        tiles[name + "_front"] = front
        tiles[name + "_side"] = casing(0, "side", trim)
        tiles[name + "_top"] = casing(0, "top")
    tiles["plate"] = plate()
    return tiles
