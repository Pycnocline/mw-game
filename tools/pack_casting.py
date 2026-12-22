"""The casting bed and the bronze bell: models in 1/16 units, tiles and item icons.

The bed is a wooden tray of damp sand with one poured channel; the bell hangs under a wooden beam.
"""
from pack_palette import TILE, centered, h, new_tile

SAND = ((128, 92, 56), (150, 110, 68), (166, 124, 78), (180, 138, 90))
BRONZE = ((104, 62, 28), (150, 96, 44), (190, 130, 62), (226, 172, 96), (248, 214, 146))
# Cells of the sand tile that show the carved channel and two small molds.
GROOVE = {(x, 8) for x in range(1, 13)} | {(5, y) for y in range(4, 8)} | {(11, y) for y in range(9, 12)}
MOLDS = {(x, y) for x in range(3, 8) for y in (3, 4)} | {(x, y) for x in range(9, 14) for y in (11, 12)}


def _sand():
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            tone = SAND[1 + int(centered(h(x, y, 211), 1.0) + 1.0) % 3]
            if (x, y) in GROOVE | MOLDS:
                tone = tuple(v // 2 for v in SAND[0])
            img.putpixel((x, y), (*tone, 255))
    return img


def _bronze():
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            shine = 3 if 3 <= x <= 5 else 2 if x < 10 else 1
            tone = BRONZE[0 if y in (3, 12) else shine]
            wear = int(centered(h(x, y, 223), 7.0))
            img.putpixel((x, y), (*(max(0, min(255, v + wear)) for v in tone), 255))
    return img


def casting_tiles():
    return {"casting_sand": _sand(), "bronze_cast": _bronze()}


def _box(lo, hi, tex):
    return {"from": lo, "to": hi, "faces": {"all": tex}}


def casting_blocks():
    """Entries without the base: prefix."""
    bed = [_box([0, 0, 0], [16, 3, 16], "planks"), _box([1, 3, 1], [15, 7, 15], "casting_sand"),
           _box([0, 3, 0], [16, 8, 1], "planks"), _box([0, 3, 15], [16, 8, 16], "planks"),
           _box([0, 3, 1], [1, 8, 15], "planks"), _box([15, 3, 1], [16, 8, 15], "planks")]
    posts = [_box([0, 0, 6], [2, 16, 10], "log_side"), _box([14, 0, 6], [16, 16, 10], "log_side"),
             _box([2, 14, 7], [14, 16, 9], "log_side")]
    bell = [_box([7, 12, 7], [9, 14, 9], "bronze_cast"), _box([5.5, 10, 5.5], [10.5, 12, 10.5], "bronze_cast"),
            _box([4.5, 5, 4.5], [11.5, 10, 11.5], "bronze_cast"), _box([3.5, 3, 3.5], [12.5, 5, 12.5], "bronze_cast"),
            _box([7, 1.5, 7], [9, 3, 9], "iron_block")]
    return {name: {"model": "faces", "render": "cutout", "faces": {"all": tex}, "parts": {"boxes": boxes}}
            for name, tex, boxes in (("casting_bed", "casting_sand", bed), ("bronze_bell", "bronze_cast", posts + bell))}


def bell_icon():
    img = new_tile()
    rows = {2: (7, 8), 3: (6, 9), 4: (5, 10), 5: (5, 10), 6: (4, 11), 7: (4, 11), 8: (4, 11), 9: (4, 11), 10: (3, 12),
            11: (2, 13), 12: (2, 13)}
    for y, (a, b) in rows.items():
        for x in range(a, b + 1):
            tone = 0 if y == 12 or x == b else 4 if x == a + 1 else 3 if x < 8 else 2
            img.putpixel((x, y), (*BRONZE[tone], 255))
    for x in (7, 8):
        img.putpixel((x, 13), (*BRONZE[1], 255))
        img.putpixel((x, 14), (*BRONZE[0], 255))
    return img
