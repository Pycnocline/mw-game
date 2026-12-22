"""Art of the universal cabinet (`mw_packs::rack`): block tiles and part icons.

A dark tech enclosure whose door shows two slot bays with status lights. Parts share one
silhouette per kind (unit, server, processor, memory, software) tinted per item.
"""
from pack_canvas import Canvas
from pack_palette import RAMPS

HULL = RAMPS["hull"]
STEEL = RAMPS["steel"]
SHELL = [(14, 17, 22, 255), (28, 32, 40, 255), (44, 50, 61, 255), (74, 83, 98, 255)]
LAMP = (77, 255, 136, 255)

# item key -> (kind, accent); the accent matches the item colour in rack_items.json.
ITEMS = {
    "rack_server": ("server", 0x4A5EA8),
    **{f"rack_cpu_t{t}": ("cpu", c) for t, c in ((1, 0x6F8FD0), (2, 0x8A7FD6), (3, 0xC06FD0))},
    **{f"rack_mem_t{t}": ("memory", c) for t, c in ((1, 0x4F9D69), (2, 0x5FB57A), (3, 0x7FD09A))},
    "rack_unit_index": ("unit", 0x3F9E62),
    "rack_unit_cache": ("unit", 0xC2772F),
    **{f"rack_unit_process_{n}": ("unit", 0x9A55B5) for n in (1, 2, 4, 8)},
    "rack_unit_load": ("unit", 0xC9A227),
    "rack_unit_forecast": ("unit", 0x2F8FA8),
    "rack_unit_camera": ("unit", 0x8A5A44),
    "rack_soft_scheduler": ("software", 0xD9D9E8),
    "rack_soft_index": ("software", 0xBFE0C8),
    "rack_soft_cache": ("software", 0xF0D0B0),
    "rack_soft_load": ("software", 0xF0E0A0),
    "rack_soft_forecast": ("software", 0xB0DCE8),
    "rack_soft_recorder": ("software", 0xD8C0B4),
}


def _rgb(color):
    return (color >> 16 & 255, color >> 8 & 255, color & 255, 255)


def _shell(c):
    c.rect(0, 0, 16, 16, SHELL[1])
    c.rect(0, 0, 16, 1, SHELL[3])
    c.rect(0, 0, 1, 16, SHELL[2])
    c.rect(15, 0, 16, 16, SHELL[0])
    c.rect(0, 15, 16, 16, SHELL[0])


def cabinet_front(size):
    c = Canvas(size)
    _shell(c)
    for y in (2, 9):
        c.rect(2, y, 14, y + 5, SHELL[0])
        c.rect(3, y + 1, 11, y + 4, SHELL[2])
        c.rect(4, y + 2, 9, y + 3, STEEL[1])
        c.rect(12, y + 2, 13, y + 3, LAMP)
    return c.image()


def cabinet_side(size):
    c = Canvas(size)
    _shell(c)
    for y in range(4, 13, 2):
        c.rect(4, y, 12, y + 1, SHELL[0])
    return c.image()


def cabinet_top(size):
    c = Canvas(size)
    _shell(c)
    c.rect(4, 4, 12, 12, SHELL[0])
    c.rect(6, 6, 10, 10, SHELL[2])
    return c.image()


def rack_tiles(size=16):
    return {"rack_front": cabinet_front(size), "rack_side": cabinet_side(size), "rack_top": cabinet_top(size)}


def rack_blocks():
    """Entries without the base: prefix."""
    faces = {"front": "rack_front", "side": "rack_side", "up": "rack_top", "down": "rack_top"}
    return {"rack_cabinet": {"feature": "factory", "model": "faces", "faces": faces}}


def _icon(size, kind, accent):
    c = Canvas(size)
    if kind in ("unit", "server"):
        c.rect(1, 4, 15, 12, SHELL[0])
        c.rect(2, 5, 14, 11, SHELL[2])
        c.rect(3, 6, 6, 10, accent)
        if kind == "server":
            for x in (7, 9, 11):
                c.rect(x, 6, x + 1, 10, HULL[1])
        else:
            c.rect(7, 7, 11, 9, accent)
        c.rect(12, 7, 13, 8, LAMP)
    elif kind == "cpu":
        for i in range(4, 12, 2):
            for box in ((i, 1, i + 1, 3), (i, 13, i + 1, 15), (1, i, 3, i + 1), (13, i, 15, i + 1)):
                c.rect(*box, STEEL[2])
        c.rect(3, 3, 13, 13, SHELL[1])
        c.rect(5, 5, 11, 11, accent)
    elif kind == "memory":
        c.rect(1, 5, 15, 11, accent)
        for x in (3, 7, 11):
            c.rect(x, 6, x + 2, 9, SHELL[0])
        for x in range(2, 14, 2):
            c.rect(x, 11, x + 1, 13, STEEL[2])
    else:
        c.rect(3, 2, 13, 14, SHELL[1])
        c.rect(5, 2, 11, 6, STEEL[2])
        c.rect(4, 8, 12, 13, accent)
    return c.image()


def rack_icons(tiles, size=16):
    from pack_iso import iso_cube
    icons = {key: _icon(size, kind, _rgb(color)) for key, (kind, color) in ITEMS.items()}
    icons["rack_cabinet"] = iso_cube(tiles["rack_top"], tiles["rack_front"], tiles["rack_side"])
    return icons
