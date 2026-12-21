"""Food and ingredient icons: saturated colors, a thick dark outline, a bright spot.

Foods read as small bright objects, so they follow a different rule from the
cool-shadow tool icons: every icon is a filled shape with a one unit dark
outline all around, three tones (shade, body, light) and one white-ish glint.
Shapes are drawn in 16 x 16 design units; the outline is added afterwards by
growing the alpha mask, so it stays one design unit wide at every tile size.
Item keys map to a form and a tint by name (`food_form`); unknown keys get none."""
import math

from PIL import Image, ImageFilter

from pack_canvas import Canvas

OUTLINE = (44, 26, 36, 255)
TINTS = {
    "wheat": (226, 184, 84), "rye": (190, 150, 96), "rice": (240, 232, 206), "maize": (244, 200, 52),
    "barley": (214, 176, 92), "carrot": (240, 130, 36), "cabbage": (132, 196, 84), "potato": (200, 152, 88),
    "bean": (122, 168, 72), "pumpkin": (238, 140, 40), "tomato": (222, 54, 48), "chili": (206, 40, 36),
    "melon": (96, 190, 96), "berry": (150, 52, 150), "grape": (120, 56, 150), "meat": (214, 92, 96),
    "fish": (150, 178, 206), "egg": (244, 226, 190), "milk": (240, 244, 250), "tofu": (244, 236, 214),
    "cheese": (248, 198, 66), "choc": (122, 70, 46), "cocoa": (122, 70, 46), "coffee": (110, 68, 44),
    "tea": (116, 154, 70), "honey": (240, 176, 40), "sugar": (246, 240, 232), "salt": (232, 236, 244),
    "shroom": (196, 150, 120), "citrus": (250, 190, 48), "nut": (170, 120, 70), "fruit": (232, 96, 80),
    "leek": (150, 204, 110), "bamboo": (160, 200, 96), "cactus": (92, 164, 84), "cucumber": (92, 170, 70),
    "plain": (236, 206, 150), "herb": (96, 170, 84), "spice": (200, 90, 40), "ice": (172, 218, 244),
}
FALLBACK = (214, 170, 96)


def _ramp(rgb):
    """Shade, body, light: shadows lean blue-violet, lights lean warm."""
    r, g, b = rgb
    dark = (int(r * 0.58 + 6), int(g * 0.52 + 4), int(b * 0.62 + 20), 255)
    light = (min(255, int(r + (255 - r) * 0.5 + 8)), min(255, int(g + (255 - g) * 0.45)), min(255, int(b + (255 - b) * 0.3 - 6)), 255)
    return dark, (r, g, b, 255), light


def _poly(c, pts, col):
    c.poly(pts, col)


def _ell(c, cx, cy, rx, ry, col, n=28):
    c.poly([(cx + rx * math.cos(2 * math.pi * i / n), cy + ry * math.sin(2 * math.pi * i / n)) for i in range(n)], col)


def _lit(c, cx, cy, rx, ry, ramp):
    """A ball of food: shade underneath, body, light blob top left, glint."""
    _ell(c, cx, cy, rx, ry, ramp[0])
    _ell(c, cx - rx * 0.1, cy - ry * 0.12, rx * 0.88, ry * 0.86, ramp[1])
    _ell(c, cx - rx * 0.35, cy - ry * 0.4, rx * 0.35, ry * 0.3, ramp[2])
    c.rect(cx - rx * 0.5, cy - ry * 0.55, cx - rx * 0.25, cy - ry * 0.3, (255, 250, 236, 255))


def _leaf(c, x, y, w=3, h=2, col=(88, 168, 72, 255)):
    _ell(c, x, y, w / 2, h / 2, col)


def f_round(c, r, ramp=None):
    _lit(c, 8, 9, 5.5, 5, r)
    _leaf(c, 8, 3.8, 4, 1.6)
    c.rect(7.5, 2.6, 8.5, 4.4, (96, 84, 40, 255))


def f_berry(c, r):
    for cx, cy in ((6, 10), (10, 10), (8, 7), (5.5, 6.5), (10.5, 6.5), (8, 12.5)):
        _lit(c, cx, cy, 2.6, 2.6, r)
    _leaf(c, 8, 3.2, 4, 1.8)


def f_root(c, r):
    _poly(c, [(3, 3), (6, 2.4), (13.5, 12), (12, 13.5), (3.5, 6)], r[0])
    _poly(c, [(3.5, 3.4), (5.6, 3), (12.6, 11.6), (11.6, 12.4), (4, 5.6)], r[1])
    _poly(c, [(4, 3.8), (5.2, 3.6), (9.6, 8), (8.6, 8.4)], r[2])
    for p in ((2, 2), (4, 1.6), (2.2, 4)):
        _leaf(c, p[0] + 0.5, p[1] + 0.5, 2.6, 1.4, (96, 176, 72, 255))


def f_tuber(c, r):
    _lit(c, 8, 9, 6, 4.6, r)
    for x, y in ((6, 9), (9.5, 8), (10, 11.5)):
        c.rect(x, y, x + 1, y + 1, r[0])


def f_cabbage(c, r):
    _lit(c, 8, 8.5, 6, 5.6, r)
    _ell(c, 8, 9.6, 2.6, 2.4, r[2])
    c.rect(7.6, 5.6, 8.4, 12.4, r[0])


def f_grain(c, r):
    c.line((8, 14), (8, 4), 0.9, (150, 130, 60, 255))
    for i, y in enumerate((3, 5.4, 7.8, 10.2)):
        _ell(c, 6, y + 0.4, 1.7, 1.1, r[1])
        _ell(c, 10, y + 0.4, 1.7, 1.1, r[0] if i % 2 else r[1])
    _ell(c, 8, 2.4, 1.1, 1.6, r[2])


def f_sack(c, r):
    _poly(c, [(4, 5), (12, 5), (13.5, 13.5), (2.5, 13.5)], (150, 110, 70, 255))
    _poly(c, [(4.6, 5.6), (11.4, 5.6), (12.6, 12.8), (3.4, 12.8)], (196, 156, 110, 255))
    _poly(c, [(5, 4), (11, 4), (12, 5.6), (4, 5.6)], r[1])
    _ell(c, 8, 9.4, 2.4, 2, r[2])


def f_meat(c, r):
    _ell(c, 8.5, 8, 5.6, 4.2, r[0])
    _ell(c, 8.2, 7.6, 4.8, 3.5, r[1])
    _ell(c, 6.6, 6.4, 2.2, 1.4, r[2])
    c.line((4, 10.6), (2, 13), 1.6, (240, 232, 214, 255))
    _ell(c, 2, 13, 1.2, 1.2, (240, 232, 214, 255))


def f_fish(c, r):
    _ell(c, 7.5, 8, 5.4, 3.2, r[0])
    _ell(c, 7.5, 7.6, 4.8, 2.7, r[1])
    _poly(c, [(11.5, 8), (14.4, 4.8), (14.4, 11.2)], r[1])
    _ell(c, 5.5, 6.6, 1.8, 1, r[2])
    c.rect(4, 7.4, 5, 8.4, OUTLINE)


def f_egg(c, r):
    _lit(c, 8, 9, 4.2, 5.2, r)


def f_bottle(c, r):
    _poly(c, [(6, 2), (10, 2), (10, 5), (12, 7), (12, 14), (4, 14), (4, 7), (6, 5)], (200, 222, 240, 255))
    _poly(c, [(4.8, 8), (11.2, 8), (11.2, 13.2), (4.8, 13.2)], r[1])
    c.rect(4.8, 8, 11.2, 9, r[2])
    c.rect(6, 2, 10, 3.4, (168, 120, 80, 255))
    c.rect(5, 6.6, 6, 12.6, (255, 255, 255, 200))


def f_block(c, r):
    _poly(c, [(2, 5), (9, 3), (14, 5.6), (7, 8)], r[2])
    _poly(c, [(2, 5), (7, 8), (7, 13.5), (2, 11)], r[1])
    _poly(c, [(7, 8), (14, 5.6), (14, 11), (7, 13.5)], r[0])


def f_loaf(c, r):
    _ell(c, 8, 9.5, 6.4, 4.2, (150, 88, 40, 255))
    _ell(c, 8, 8.8, 5.8, 3.6, (220, 158, 78, 255))
    _ell(c, 6.4, 7.6, 2.6, 1.3, (248, 208, 128, 255))
    for x in (6, 9, 12):
        c.line((x, 8), (x + 1, 10), 0.8, (160, 98, 44, 255))


def f_pie(c, r):
    _ell(c, 8, 10, 6.6, 3.6, (160, 98, 44, 255))
    _ell(c, 8, 8.6, 6, 3.6, (226, 164, 84, 255))
    _ell(c, 8, 8.2, 3.6, 1.8, r[1])
    _ell(c, 6.6, 7.6, 1.6, 0.8, r[2])


def f_cake(c, r):
    _poly(c, [(3, 7), (13, 7), (13, 13.5), (3, 13.5)], (214, 160, 92, 255))
    _poly(c, [(3, 5), (13, 5), (13, 8.4), (11, 7.6), (9.4, 9), (7.6, 7.6), (5.6, 9), (3, 7.8)], r[1])
    c.rect(3, 5, 13, 6.2, r[2])
    c.rect(7.4, 2.4, 8.6, 5, (240, 80, 80, 255))
    c.rect(7.4, 1.6, 8.6, 2.6, (255, 220, 90, 255))


def f_cookie(c, r):
    _lit(c, 8, 8.6, 5.6, 5.2, _ramp((212, 160, 92)))
    for x, y in ((6, 7), (10, 7.4), (8, 10.4), (11, 10)):
        c.rect(x, y, x + 1.6, y + 1.4, r[0] if r[1] != (212, 160, 92, 255) else (96, 56, 40, 255))


def f_burger(c, r):
    _ell(c, 8, 5.6, 5.8, 3.2, (214, 148, 70, 255))
    _ell(c, 6.4, 4.6, 2, 1, (248, 208, 128, 255))
    c.rect(2.4, 8, 13.6, 9.4, (96, 176, 72, 255))
    c.rect(2.8, 9.4, 13.2, 11.2, r[0])
    _ell(c, 8, 12.2, 5.6, 1.8, (196, 130, 60, 255))


def f_bowl(c, r):
    _poly(c, [(2, 8), (14, 8), (12.6, 12.4), (10.6, 13.8), (5.4, 13.8), (3.4, 12.4)], (230, 224, 214, 255))
    _poly(c, [(3, 12.2), (13, 12.2), (11.6, 13.2), (4.4, 13.2)], (150, 140, 170, 255))
    _ell(c, 8, 8, 6, 2.4, r[0])
    _ell(c, 8, 8, 5.2, 1.9, r[1])
    _ell(c, 6.4, 7.6, 1.6, 0.7, r[2])
    for x in (6.5, 9.5):
        c.line((x, 5.8), (x + 0.8, 3.6), 0.8, (255, 255, 255, 170))


def f_mug(c, r):
    _poly(c, [(3, 5), (11, 5), (10.4, 13.4), (3.6, 13.4)], (232, 226, 216, 255))
    _ell(c, 7, 5.4, 4, 1.3, r[1])
    c.line((11, 6.4), (13.4, 7.4), 1.4, (232, 226, 216, 255))
    c.line((13.4, 7.4), (11, 10.6), 1.4, (232, 226, 216, 255))
    c.rect(4.2, 6.4, 5.4, 11.8, (255, 255, 255, 190))


def f_skewer(c, r):
    c.line((2.5, 13.5), (13.5, 2.5), 1, (176, 136, 90, 255))
    for t in (0.35, 0.55, 0.75):
        x, y = 2.5 + 11 * t, 13.5 - 11 * t
        _lit(c, x, y, 2.1, 2.1, _ramp((236, 150, 80)) if t != 0.55 else r)


def f_jar(c, r):
    _poly(c, [(4, 4), (12, 4), (13, 6), (13, 13.4), (3, 13.4), (3, 6)], (196, 218, 238, 255))
    _poly(c, [(4, 7), (12, 7), (12, 12.6), (4, 12.6)], r[1])
    c.rect(4, 7, 12, 8, r[2])
    c.rect(3.4, 2.2, 12.6, 4.2, (200, 70, 60, 255))
    c.rect(4.6, 5, 5.6, 12, (255, 255, 255, 190))


def f_cone(c, r):
    _poly(c, [(5, 8), (11, 8), (8, 14.4)], (222, 164, 88, 255))
    _lit(c, 8, 6, 3.6, 3.2, r)
    _lit(c, 8, 3.8, 2.2, 1.8, _ramp((244, 244, 240)))


FORMS = {
    "round": f_round, "berry": f_berry, "root": f_root, "tuber": f_tuber, "cabbage": f_cabbage, "grain": f_grain,
    "sack": f_sack, "meat": f_meat, "fish": f_fish, "egg": f_egg, "bottle": f_bottle, "block": f_block,
    "loaf": f_loaf, "pie": f_pie, "cake": f_cake, "cookie": f_cookie, "burger": f_burger, "bowl": f_bowl,
    "mug": f_mug, "skewer": f_skewer, "jar": f_jar, "cone": f_cone,
}
INGREDIENT_FORMS = {
    "carrot": "root", "potato": "tuber", "cabbage": "cabbage", "tomato": "round", "chili": "root", "melon": "round",
    "pumpkin": "round", "bean": "grain", "berry": "berry", "meat": "meat", "egg": "egg", "milk": "bottle",
    "tofu": "block", "chocolate": "block", "dried": "berry", "sugar": "sack", "salt": "sack", "spice": "sack",
    "coffee": "sack", "tea": "sack", "cocoa": "sack", "ice": "block",
}
DISH_FORMS = {
    "bake": "loaf", "pie": "pie", "cake": "cake", "cookie": "cookie", "burger": "burger", "flatbread": "loaf",
    "drink": "mug", "infuse": "mug", "brew": "bottle", "skewer": "skewer", "paste": "jar", "pickle": "jar",
    "frozen": "cone", "sweet": "cake", "steam": "loaf",
}
DISH_BOWL = ("soup", "stew", "porridge", "noodle", "salad", "rice", "fry", "stirfry")


def _tint(parts):
    for p in reversed(parts):
        if p in TINTS:
            return TINTS[p]
    return FALLBACK


def food_form(key):
    """(form, tint) for an item key, or None when the key is not food."""
    parts = key.split("_")
    head = parts[0]
    if head == "dish" and len(parts) > 1:
        kind = parts[1]
        form = DISH_FORMS.get(kind) or ("bowl" if kind in DISH_BOWL else "bowl")
        return form, _tint(parts[2:])
    if head == "produce" and len(parts) > 1:
        return ("grain" if parts[1] in ("wheat", "rye", "rice", "maize", "bean") else INGREDIENT_FORMS.get(parts[1], "round")), _tint(parts[1:])
    if head == "flour":
        return "sack", _tint(parts[1:])
    if key in ("meat_raw", "roast_meat"):
        return "meat", TINTS["meat"] if key == "meat_raw" else (170, 90, 52)
    if key in ("egg", "milk", "tofu", "chocolate", "sugar", "salt", "ice_shard", "dried_grape", "coffee_ground", "tea_dried", "cocoa_powder", "spice_herb", "spice_chili"):
        return INGREDIENT_FORMS[parts[0]], _tint(parts)
    return None


def _outline(img, size):
    """Surround the drawing with a dark line one design unit wide."""
    grow = max(1, size // 16) * 2 + 1
    alpha = img.getchannel("A")
    ring = alpha.filter(ImageFilter.MaxFilter(grow))
    shape = Image.new("RGBA", img.size, OUTLINE)
    shape.putalpha(ring)
    return Image.alpha_composite(shape, img)


def food_icon(size, form, tint):
    """One food icon; the 16 unit design is padded so the outline stays inside the tile."""
    c = Canvas(size)
    FORMS[form](c, _ramp(tint))
    img = c.image()
    if size == 16:  # at 16 the line may only use pixels the shape leaves free
        alpha = img.getchannel("A").point(lambda v: 255 if v else 0)
        img.putalpha(alpha)
    return _outline(img, size)


def food_icons(size, keys):
    """Icons for every key that is food, at the tile size."""
    out = {}
    for key in keys:
        hit = food_form(key)
        if hit:
            out[key] = food_icon(size, *hit)
    return out
