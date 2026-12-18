"""Fallback item icons. Any registered item without a hand-drawn icon gets one
derived from its category and its registry color, so the pack never lacks coverage
and new content can land before its final art. Hand-drawn icons always win; this
module only fills gaps. Deterministic: the same item always yields the same icon."""
from pack_compose import derive_ramp
from pack_iso import iso_cube
from pack_palette import TILE, h, new_tile, noise_tile

SHAPES = ("ingot", "lump", "dust", "plate")


def _rgb(color):
    return ((color >> 16) & 255, (color >> 8) & 255, color & 255)


def _seed(key):
    return sum(ord(ch) * (i + 7) for i, ch in enumerate(key)) % 9973


def _ingot(c):
    img = new_tile()
    for y in range(6, 12):
        for x in range(2 + (11 - y) // 2, 14 - (y - 6) // 2):
            img.putpixel((x, y), c[4] if y == 6 else c[3] if y < 9 else c[2])
    for x in range(3, 13):
        img.putpixel((x, 12), c[0])
    return img


def _lump(c):
    img = new_tile()
    for y in range(4, 13):
        for x in range(3, 13):
            if (x - 7.5) ** 2 / 20 + (y - 8.5) ** 2 / 16 < 1:
                img.putpixel((x, y), c[4] if y < 7 else c[2] if y < 10 else c[0])
    return img


def _dust(c):
    img = new_tile()
    for y in range(7, 13):
        for x in range(3 + (12 - y) // 2, 13 - (12 - y) // 2):
            img.putpixel((x, y), c[4] if (x * 3 + y) % 5 == 0 else c[3] if y < 10 else c[2])
    for x in range(4, 12):
        img.putpixel((x, 13), c[0])
    return img


def _plate(c):
    img = new_tile()
    for y in range(5, 12):
        for x in range(2, 14):
            img.putpixel((x, y), c[4] if y == 5 else c[2] if y < 10 else c[1])
    return img


def _tool(c):
    """A pick: a handle and a curved head in the item color."""
    img = new_tile()
    for i in range(2, 14):
        img.putpixel((i, 15 - i), (120, 92, 64, 255))
    for k in range(-4, 5):
        x, y = 8 + k, 3 + abs(k) // 2 + (2 if abs(k) > 2 else 0)
        img.putpixel((min(15, max(0, x)), y), c[4 if k < 0 else 3])
        img.putpixel((min(15, max(0, x)), y + 1), c[1])
    return img


def _device_tile(c, front):
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            edge = x in (0, TILE - 1) or y in (0, TILE - 1)
            img.putpixel((x, y), c[0] if edge else c[3] if y == 1 or x == 1 else c[2])
    if front:  # a dark window with a lit core
        for y in range(4, 11):
            for x in range(3, 13):
                img.putpixel((x, y), c[0])
        for y in range(6, 9):
            for x in range(5, 11):
                img.putpixel((x, y), c[4])
    return img


def fallback_icon(item):
    key, category = item["key"], item["category"]
    c = derive_ramp(_rgb(item["color"]))
    if category == "tool":
        return _tool(c)
    if category == "device":
        return iso_cube(_device_tile(c, False), _device_tile(c, True), _device_tile(c, False))
    if category == "block":
        tile = noise_tile(c[1:5], _seed(key), contrast=0.4)
        return iso_cube(tile, tile)
    return {"ingot": _ingot, "lump": _lump, "dust": _dust, "plate": _plate}[SHAPES[_seed(key) % len(SHAPES)]](c)


def fallback_icons(items, drawn):
    """Icons for every item whose key is not in `drawn`."""
    return {i["key"]: fallback_icon(i) for i in items if i["key"] not in drawn}
