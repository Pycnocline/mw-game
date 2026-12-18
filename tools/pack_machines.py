"""Machine casings, cables, pipes and plates. Machines share one riveted slate
panel; an amber indicator strip says "powered", teal says "fluid or items"."""
from pack_palette import RAMPS, TILE, h, new_tile, noise_tile, pick

STEEL, AMBER, TEAL = RAMPS["steel"], RAMPS["amber"], RAMPS["teal"]


def casing(seed, kind):
    img = noise_tile(STEEL, seed, bias=-0.05, contrast=0.55)
    for i in range(TILE):
        for p in ((i, 0), (i, TILE - 1), (0, i), (TILE - 1, i)):
            img.putpixel(p, STEEL[0] if p[0] in (0, TILE - 1) or p[1] == TILE - 1 else STEEL[4])
    for p in ((2, 2), (13, 2), (2, 13), (13, 13)):
        img.putpixel(p, STEEL[4])
        img.putpixel((p[0] + 1, p[1] + 1), STEEL[0])
    if kind == "top":
        for x in range(4, 12):
            img.putpixel((x, 8), STEEL[1])
    return img


def strip(img, y, colors, width=8):
    for x in range((TILE - width) // 2, (TILE + width) // 2):
        img.putpixel((x, y), colors[3])
        img.putpixel((x, y + 1), colors[1])


def front_generator():
    img = casing(201, "front")
    for y in range(5, 12):
        for x in range(4, 12):
            img.putpixel((x, y), STEEL[0] if (x + y) % 2 else STEEL[1])  # vent grille
    for x in range(5, 11):
        img.putpixel((x, 7), AMBER[4])
        img.putpixel((x, 8), AMBER[3])
        img.putpixel((x, 9), AMBER[2])
    strip(img, 3, AMBER)
    return img


def front_press():
    img = casing(211, "front")
    for y in range(4, 11):
        for x in range(4, 12):
            img.putpixel((x, y), STEEL[1])
    for x in range(4, 12):
        img.putpixel((x, 4), STEEL[4])
        img.putpixel((x, 10), STEEL[0])
    for y in range(6, 9):  # ram head
        for x in range(6, 10):
            img.putpixel((x, y), STEEL[3] if y == 6 else STEEL[2])
    strip(img, 12, AMBER, 6)
    return img


def front_assembler():
    img = casing(221, "front")
    for x in range(3, 13):
        img.putpixel((x, 5), STEEL[0])
        img.putpixel((x, 6), STEEL[3])
    for y in range(6, 12):  # robot arm
        img.putpixel((8, y), STEEL[4])
        img.putpixel((9, y), STEEL[1])
    img.putpixel((7, 11), AMBER[4])
    img.putpixel((10, 11), AMBER[4])
    strip(img, 3, TEAL)
    return img


def front_warehouse():
    img = casing(231, "front")
    for y in range(4, 13):
        for x in range(3, 13):
            img.putpixel((x, y), STEEL[1])
    for y in (6, 9, 12):  # slat shelves
        for x in range(3, 13):
            img.putpixel((x, y), STEEL[4] if y != 12 else STEEL[0])
    for x in (5, 8, 11):
        img.putpixel((x, 7), TEAL[3])
        img.putpixel((x, 10), TEAL[3])
    return img


def cable_core():
    img = new_tile()
    for y in range(5, 11):
        for x in range(5, 11):
            edge = x in (5, 10) or y in (5, 10)
            img.putpixel((x, y), AMBER[1] if edge else AMBER[3 if y < 8 else 2])
    return img


def cable_arm():
    img = new_tile()
    for y in range(5, 11):
        for x in range(TILE):
            edge = y in (5, 10)
            img.putpixel((x, y), AMBER[1] if edge else AMBER[3 if y < 8 else 2])
        # insulation bands every four pixels
    for x in range(1, TILE, 4):
        for y in range(5, 11):
            img.putpixel((x, y), RAMPS["amber"][0])
    return img


def pipe_core():
    img = new_tile()
    for y in range(4, 12):
        for x in range(4, 12):
            edge = x in (4, 11) or y in (4, 11)
            img.putpixel((x, y), TEAL[0] if edge else pick(TEAL, 0.5 + 0.1 * (7 - y) / 4))
    return img


def pipe_arm():
    img = new_tile()
    for y in range(4, 12):
        for x in range(TILE):
            edge = y in (4, 11)
            img.putpixel((x, y), TEAL[0] if edge else TEAL[3 if y < 8 else 2])
    for y in range(4, 12):
        img.putpixel((7, y), TEAL[4] if y < 8 else TEAL[1])  # joint ring highlight
    return img


def plate():
    img = noise_tile(STEEL, 241, bias=0.0, contrast=0.4)
    for i in range(TILE):
        img.putpixel((i, 7), STEEL[0])
        img.putpixel((7, i), STEEL[0])
        img.putpixel((i, 8), STEEL[4])
        img.putpixel((8, i), STEEL[4])
    for y in range(TILE):
        for x in range(TILE):
            if h(x, y, 243) > 0.985:
                img.putpixel((x, y), AMBER[2])  # rust fleck
    return img


def machine_tiles():
    fronts = {
        "generator": front_generator(), "press": front_press(),
        "assembler": front_assembler(), "warehouse": front_warehouse(),
    }
    tiles = {}
    for i, (name, front) in enumerate(fronts.items()):
        tiles[name + "_front"] = front
        tiles[name + "_side"] = casing(300 + i, "side")
        tiles[name + "_top"] = casing(310 + i, "top")
    tiles.update({
        "cable_core": cable_core(), "cable_arm": cable_arm(),
        "pipe_core": pipe_core(), "pipe_arm": pipe_arm(), "plate": plate(),
    })
    return tiles
