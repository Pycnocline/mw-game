"""Icons for the first content tier that are not composed from a form template:
charcoal, and the machine blocks as isometric cubes."""
from pack_iso import iso_cube
from pack_palette import RAMPS, new_tile


def charcoal():
    img, c = new_tile(), RAMPS["coal"]
    for y in range(4, 13):
        for x in range(3, 13):
            if (x - 7.5) ** 2 / 20 + (y - 8.5) ** 2 / 16 < 1:
                img.putpixel((x, y), c[3] if y < 7 else c[2] if y < 10 else c[1])
    for x, y in ((5, 6), (8, 5), (6, 9), (9, 8)):  # wood-grain cracks
        img.putpixel((x, y), RAMPS["bark"][2])
        img.putpixel((x + 1, y + 1), c[0])
    return img


def labeler():
    """Hand tag printer: a pearl-metal body, a violet screen and a tag strip coming out."""
    img, hull, pearl, violet = new_tile(), RAMPS["hull"], RAMPS["pearl"], RAMPS["violet"]
    for y in range(4, 12):  # body
        for x in range(3, 12):
            edge = x in (3, 11) or y in (4, 11)
            img.putpixel((x, y), hull[0] if edge else pearl[3] if y < 6 else pearl[2])
    for y in range(6, 9):  # screen
        for x in range(5, 10):
            img.putpixel((x, y), violet[3] if y == 6 else violet[2])
    img.putpixel((6, 7), violet[4])
    for x in (5, 7, 9):  # buttons
        img.putpixel((x, 10), hull[3])
    for y in range(11, 15):  # printed tag strip with a notch
        for x in range(9, 13):
            img.putpixel((x, y), pearl[4] if (x, y) != (11, 14) else violet[3])
    img.putpixel((12, 14), hull[1])
    return img


def tier1_icons(t):
    return {
        "charcoal": charcoal(),
        "labeler": labeler(),
        "crusher": iso_cube(t["crusher_top"], t["crusher_front"], t["crusher_side"]),
        "battery": iso_cube(t["battery_top"], t["battery_front"], t["battery_side"]),
        **{m: iso_cube(t[m + "_top"], t[m + "_front"], t[m + "_side"])
           for m in ("lathe_t1", "wire_drawer_t1", "former_t1", "water_pump_t1", "electrolyzer_t1", "still_t1",
                     "fractionator_t2", "fractionator_t3", "cooling_rack", "cooler_t2", "smelting_furnace_t1")},
    }
