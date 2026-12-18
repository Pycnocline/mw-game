"""16x16 item icons: ingots, plates, gear and raw lumps, drawn from the ramps."""
from pack_palette import RAMPS, TILE, new_tile

METALS = ("copper", "tin", "iron")


def ingot(metal):
    c = RAMPS[metal]
    img = new_tile()
    for y in range(6, 12):
        for x in range(2 + (11 - y) // 2, 14 - (y - 6) // 2):
            top = y == 6
            img.putpixel((x, y), c[4] if top else c[3] if y < 9 else c[2])
    for x in range(3, 13):
        img.putpixel((x, 12), c[0])
    return img


def plate_item(metal):
    c = RAMPS[metal]
    img = new_tile()
    for y in range(5, 12):
        for x in range(3, 13):
            edge = x in (3, 12) or y in (5, 11)
            img.putpixel((x, y), c[4] if y == 5 else c[0] if edge else c[2])
    return img


def gear():
    c = RAMPS["steel"]
    img = new_tile()
    cx = cy = 7.5
    for y in range(TILE):
        for x in range(TILE):
            d = ((x - cx) ** 2 + (y - cy) ** 2) ** 0.5
            tooth = (x + y) % 4 < 2 and 5.5 <= d <= 7.3
            if d <= 5.5 and d >= 2.2 or tooth:
                img.putpixel((x, y), c[3] if y < 8 else c[1])
    return img


def lump(metal):
    c = RAMPS[metal]
    img = new_tile()
    for y in range(4, 13):
        for x in range(3, 13):
            if (x - 7.5) ** 2 / 20 + (y - 8.5) ** 2 / 16 < 1:
                img.putpixel((x, y), c[4] if y < 7 else c[2] if y < 10 else c[0])
    return img


def item_icons():
    icons = {"gear_steel": gear(), "coal": lump("coal")}
    for m in METALS:
        icons["ingot_" + m] = ingot(m)
        icons["plate_" + m] = plate_item(m)
    return icons
