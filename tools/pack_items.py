"""16x16 item icons keyed by the item keys of mw-items. Block items are small
isometric cubes composed from the block's own tiles; materials and tools are
drawn from the ramps."""
from pack_palette import RAMPS, TILE, new_tile

SHADE = {"left": 0.82, "right": 0.62}


def shade(px, k):
    return (int(px[0] * k), int(px[1] * k), int(min(255, px[2] * k + 8)), px[3])


def iso_cube(top, left, right=None):
    right = right or left
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            a, b = (x - 7.5) / 8, (y - 4) / 4
            if abs(a) + abs(b) <= 1:
                px = top.getpixel((int(((a + b) / 2 + 0.5) * 15.99), int(((b - a) / 2 + 0.5) * 15.99)))
                img.putpixel((x, y), px)
                continue
            y0 = 8 - 4 * abs(a)
            if y0 <= y < y0 + 8 and y > 3.5:
                side, k = (left, "left") if x < 8 else (right, "right")
                u = int((x % 8 + (0 if x < 8 else 0)) * 2) % 16
                v = int((y - y0) * 2) % 16
                px = side.getpixel((u, v))
                if px[3]:
                    img.putpixel((x, y), shade(px, SHADE[k]))
    return img


def lump(ramp_name, specks=None):
    c = RAMPS[ramp_name]
    img = new_tile()
    for y in range(4, 13):
        for x in range(3, 13):
            if (x - 7.5) ** 2 / 20 + (y - 8.5) ** 2 / 16 < 1:
                img.putpixel((x, y), c[4] if y < 7 else c[2] if y < 10 else c[0])
    for p in specks or ():
        img.putpixel(p, RAMPS["steel"][4])
    return img


def ore_lump(metal):
    img = lump("slate")
    for p in ((6, 7), (9, 6), (8, 10), (5, 9), (10, 9)):
        img.putpixel(p, RAMPS[metal][3])
        img.putpixel((p[0] + 1, p[1]), RAMPS[metal][2])
    return img


def ingot(metal):
    c = RAMPS[metal]
    img = new_tile()
    for y in range(6, 12):
        for x in range(2 + (11 - y) // 2, 14 - (y - 6) // 2):
            img.putpixel((x, y), c[4] if y == 6 else c[3] if y < 9 else c[2])
    for x in range(3, 13):
        img.putpixel((x, 12), c[0])
    return img


def gear():
    c = RAMPS["steel"]
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            d = ((x - 7.5) ** 2 + (y - 7.5) ** 2) ** 0.5
            if 2.2 <= d <= 5.5 or ((x + y) % 4 < 2 and 5.5 <= d <= 7.3):
                img.putpixel((x, y), c[3] if y < 8 else c[1])
    return img


def stick():
    img = new_tile()
    for i in range(3, 13):
        img.putpixel((i, 15 - i), RAMPS["wood"][3])
        img.putpixel((i + 1, 15 - i), RAMPS["bark"][2])
    return img


def wire():
    img, c = new_tile(), RAMPS["copper"]
    for y in range(4, 12):
        for x in range(4, 12):
            if (x - 7.5) ** 2 + (y - 7.5) ** 2 <= 16 and (x - 7.5) ** 2 + (y - 7.5) ** 2 >= 4:
                img.putpixel((x, y), c[4] if (x + y) % 3 == 0 else c[2] if y < 8 else c[1])
    return img


def circuit():
    img, g, t = new_tile(), RAMPS["vine"], RAMPS["teal"]
    for y in range(3, 13):
        for x in range(3, 13):
            img.putpixel((x, y), g[1] if x in (3, 12) or y in (3, 12) else g[2])
    for x in range(5, 11):
        img.putpixel((x, 6), t[4])
        img.putpixel((x, 9), t[3])
    img.putpixel((7, 7), RAMPS["amber"][4])
    img.putpixel((7, 8), RAMPS["amber"][3])
    return img


def dust(metal):
    """A small heap of grains."""
    c = RAMPS[metal]
    img = new_tile()
    for y in range(7, 13):
        for x in range(3 + (12 - y) // 2, 13 - (12 - y) // 2):
            img.putpixel((x, y), c[4] if (x * 3 + y) % 5 == 0 else c[3] if y < 10 else c[2])
    for x in range(4, 12):
        img.putpixel((x, 13), c[0])
    return img


def plate(metal):
    c = RAMPS[metal]
    img = new_tile()
    for y in range(5, 12):
        for x in range(2, 14):
            img.putpixel((x, y), c[4] if y == 5 else c[2] if y < 10 else c[1])
    return img


def charcoal():
    img = lump("coal", ((5, 7), (8, 9), (10, 7)))
    for p in ((6, 5), (9, 11)):
        img.putpixel(p, RAMPS["bark"][1])
    return img


def pick(head):
    img, c = new_tile(), RAMPS[head]
    for i in range(2, 14):
        img.putpixel((i, 15 - i), RAMPS["wood"][3])
    for k in range(-4, 5):
        x, y = 8 + k, 3 + abs(k) // 2 + (2 if abs(k) > 2 else 0) - 0
        img.putpixel((min(15, max(0, x)), y), c[4 if k < 0 else 3])
        img.putpixel((min(15, max(0, x)), y + 1), c[1])
    return img


def item_icons(tiles):
    t = tiles
    icons = {
        "log": iso_cube(t["log_top"], t["log_side"]),
        "plank": iso_cube(t["planks"], t["planks"]),
        "stone": iso_cube(t["stone"], t["stone"]),
        "cobble": iso_cube(t["rubble"], t["rubble"]),
        "sand": iso_cube(t["sand"], t["sand"]),
        "glass": iso_cube(t["glass"], t["glass"]),
        "torch": t["torch"],
        "furnace": iso_cube(t["furnace_side"], t["furnace_front"], t["furnace_side"]),
        "workbench": iso_cube(t["workbench_top"], t["workbench_side"]),
        "chest": iso_cube(t["chest_top"], t["chest_front"], t["chest_side"]),
        "generator": iso_cube(t["generator_top"], t["generator_front"], t["generator_side"]),
        "press": iso_cube(t["press_top"], t["press_front"], t["press_side"]),
        "stick": stick(), "coal": lump("coal", ((6, 6), (9, 8))),
        "copper_ore": ore_lump("copper"), "iron_ore": ore_lump("iron"),
        "copper_ingot": ingot("copper"), "iron_ingot": ingot("iron"),
        "charcoal": charcoal(), "copper_dust": dust("copper"), "iron_dust": dust("iron"),
        "copper_plate": plate("copper"), "iron_plate": plate("iron"),
        "crusher": iso_cube(t["press_top"], t["press_front"], t["press_side"]),
        "battery": iso_cube(t["tank_top"], t["tank_side"], t["tank_side"]),
        "gear": gear(), "wire": wire(), "circuit": circuit(),
        "wooden_pick": pick("wood"), "copper_pick": pick("copper"), "iron_pick": pick("iron"),
    }
    from pack_icons_survival import survival_icons
    icons.update(survival_icons(t))
    return icons
