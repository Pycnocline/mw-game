"""Icons for survival and backpack items: fiber, straps, cores, bags and packs,
plus block items added with the survival mode."""
from PIL import Image

from pack_iso import iso_cube
from pack_palette import RAMPS, TILE, new_tile

WOOD, BARK, STEEL, AMBER, TEAL = (RAMPS[k] for k in ("wood", "bark", "steel", "amber", "teal"))


def fill(img, x0, y0, x1, y1, colors):
    """Fill a box with a top-lit gradient from colors (light first)."""
    for y in range(y0, y1):
        c = colors[min(len(colors) - 1, (y - y0) * len(colors) // max(1, y1 - y0))]
        for x in range(x0, x1):
            img.putpixel((x, y), c)


def fiber():
    img, c = new_tile(), RAMPS["sand"]
    for k, x in enumerate(range(3, 13, 2)):
        for y in range(3 + k % 2, 13 - (k % 3)):
            img.putpixel((x + (1 if y % 5 == 0 else 0), y), c[3] if k % 2 else c[2])
    for y in (7, 8):
        for x in range(2, 14):
            img.putpixel((x, y), RAMPS["vine"][2] if y == 7 else RAMPS["vine"][0])
    return img


def strap():
    img = new_tile()
    for i in range(2, 14):
        for d in (0, 1, 2):
            img.putpixel((i, 13 - i + d), BARK[3] if d == 0 else WOOD[1] if d == 1 else BARK[1])
    for p in ((7, 7), (8, 7), (7, 8), (8, 8)):
        img.putpixel(p, STEEL[4] if p == (7, 7) else STEEL[2])
    return img


def bulk_core():
    img = new_tile()
    for y in range(3, 13):
        for x in range(3, 13):
            d = abs(x - 7.5) + abs(y - 7.5)
            if d <= 6:
                img.putpixel((x, y), TEAL[4] if d <= 1.5 else TEAL[3] if d <= 3 else TEAL[1] if d <= 5 else STEEL[0])
    for p in ((7, 2), (8, 13), (2, 8), (13, 7)):
        img.putpixel(p, STEEL[3])
    return img


def pouch():
    img, c = new_tile(), RAMPS["tin"]
    for y in range(6, 14):
        half = 3 + (y - 6) // 2
        for x in range(8 - half, 8 + half):
            img.putpixel((x, y), c[3] if x < 8 and y < 10 else c[2] if y < 12 else c[1])
    for x in range(6, 10):
        img.putpixel((x, 5), c[3])
        img.putpixel((x, 6), c[0])
    for p in ((5, 3), (6, 4), (9, 4), (10, 3)):
        img.putpixel(p, AMBER[2])
    return img


def pack_base(body, edge, flap):
    img = new_tile()
    for y in range(3, 14):
        for x in range(4, 12):
            img.putpixel((x, y), edge if x in (4, 11) or y in (3, 13) else body[2 if y < 8 else 1])
    for y in range(4, 8):
        for x in range(5, 11):
            img.putpixel((x, y), flap[3] if y < 6 else flap[1])
    img.putpixel((7, 7), STEEL[4])
    img.putpixel((8, 7), STEEL[3])
    for y in range(6, 13):
        img.putpixel((3, y), edge)
        img.putpixel((12, y), edge)
    return img


def leather_pack():
    return pack_base(RAMPS["copper"], BARK[0], BARK)


def frame_pack():
    img = pack_base(STEEL, STEEL[0], STEEL)
    for y in range(3, 14):
        img.putpixel((2, y), STEEL[4])
        img.putpixel((13, y), STEEL[3])
    for x in range(2, 14):
        img.putpixel((x, 2), STEEL[4])
        img.putpixel((x, 14), STEEL[1])
    img.putpixel((7, 9), AMBER[3])
    img.putpixel((8, 9), AMBER[3])
    return img


def segment(arm):
    img = new_tile()
    for i in range(2, 14):
        for d in range(4):
            y = 13 - i + d - 1
            if 0 <= y < TILE:
                img.putpixel((i, y), arm.getpixel((i, 5 + d)))
    return img


def tint(img, rgb):
    out = img.copy()
    for y in range(TILE):
        for x in range(TILE):
            r, g, b, a = out.getpixel((x, y))
            out.putpixel((x, y), (r * rgb[0] // 255, g * rgb[1] // 255, b * rgb[2] // 255, a))
    return out


def grass_block(t):
    top = tint(t["grass_top"], (150, 200, 90))
    side = t["dirt"].copy()
    side.alpha_composite(tint(t["grass_side_overlay"], (150, 200, 90)))
    return iso_cube(top, side)


def plate_icon():
    c = RAMPS["iron"]
    img = new_tile()
    for y in range(5, 12):
        for x in range(3, 13):
            edge = x in (3, 12) or y in (5, 11)
            img.putpixel((x, y), c[4] if y == 5 else c[0] if edge else c[2])
    return img


def conduit_icons(t):
    """物品管和流体管各档的物品图标：画对应档位方块的管臂，一档沿用旧名。"""
    out = {"fluid_pipe": segment(t["fluid_pipe_t0_arm"])}
    for n in range(1, 8):
        out[f"pipe_t{n}"] = segment(t[f"pipe_t{n}_arm"])
        out[f"fluid_pipe_t{n}"] = segment(t[f"fluid_pipe_t{n}_arm"])
    out["tank"] = iso_cube(t["tank_top"], t["tank_side"], t["tank_side"])
    return out


def crop_stick():
    """Two sticks crossed."""
    img = new_tile()
    for i in range(3, 13):
        for x in (i, 15 - i):
            img.putpixel((x, 15 - i), WOOD[3])
            img.putpixel((x + 1, 15 - i), BARK[2])
    return img


def survival_icons(t):
    return {
        **conduit_icons(t),
        "fiber": fiber(), "strap": strap(), "bulk_core": bulk_core(), "pouch": pouch(),
        "leather_pack": leather_pack(), "frame_pack": frame_pack(),
        "assembler": iso_cube(t["assembler_top"], t["assembler_front"], t["assembler_side"]),
        "warehouse": iso_cube(t["warehouse_top"], t["warehouse_front"], t["warehouse_side"]),
        "cable": segment(t["cable_t0_arm"]), "pipe": segment(t["pipe_t0_arm"]),
        "plate": plate_icon(), "grass": grass_block(t), "crop_stick": crop_stick(),
    }
