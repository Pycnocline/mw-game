"""Fallback item icons. Any registered item without a hand-drawn icon gets one
derived from its category and its registry color, so the pack never lacks coverage
and new content can land before its final art. Hand-drawn icons always win; this
module only fills gaps. Deterministic: the same item always yields the same icon."""
from pack_compose import derive_ramp
from pack_icon_kit import dust, ingot, lump, pick, plate
from pack_iso import iso_cube
from pack_palette import TILE, new_tile, noise_tile

SHAPES = ("ingot", "lump", "dust", "plate")


def _rgb(color):
    return ((color >> 16) & 255, (color >> 8) & 255, color & 255)


def _seed(key):
    return sum(ord(ch) * (i + 7) for i, ch in enumerate(key)) % 9973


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


def fallback_icon(item, size=TILE):
    key, category = item["key"], item["category"]
    c = derive_ramp(_rgb(item["color"]))
    if category == "tool":
        return pick(size, c)
    if category == "device":
        return iso_cube(_device_tile(c, False), _device_tile(c, True), _device_tile(c, False))
    if category == "block":
        tile = noise_tile(c[1:5], _seed(key), contrast=0.4)
        return iso_cube(tile, tile)
    return {"ingot": ingot, "lump": lump, "dust": dust, "plate": plate}[SHAPES[_seed(key) % len(SHAPES)]](size, c)


def fallback_icons(items, drawn, size=TILE):
    """Icons for every item whose key is not in `drawn`."""
    return {i["key"]: fallback_icon(i, size) for i in items if i["key"] not in drawn}
