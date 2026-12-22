"""Look of the command post (a console with a top-view screen) and the work depot.

Mirrors `mw_command::POST_BLOCK` and `mw_crew::DEPOT_BLOCK`. Final art is the art owner's.
"""
from pack_canvas import Canvas
from pack_palette import RAMPS

HULL = RAMPS["hull"]
STEEL = RAMPS["steel"]
SCREEN = [(12, 40, 52, 255), (38, 112, 120, 255), (140, 224, 210, 255)]
AMBER = (255, 178, 74, 255)


def post_side(size):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, HULL[2])
    c.rect(0, 0, 16, 2, STEEL[2])
    c.rect(0, 15, 16, 16, HULL[0])
    c.rect(3, 4, 13, 10, STEEL[0])
    c.rect(4, 5, 12, 9, SCREEN[0])
    c.rect(5, 6, 8, 8, SCREEN[1])
    c.rect(9, 6, 10, 7, AMBER)
    c.rect(3, 12, 13, 13, HULL[1])
    return c.image()


def post_top(size):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, STEEL[2])
    c.rect(1, 1, 15, 15, SCREEN[0])
    for line in (5, 10):
        c.rect(line, 1, line + 1, 15, SCREEN[1])
        c.rect(1, line, 15, line + 1, SCREEN[1])
    c.rect(6, 6, 10, 10, SCREEN[2])
    c.rect(11, 3, 13, 5, AMBER)
    return c.image()


def depot_side(size):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, HULL[2])
    c.rect(0, 0, 16, 2, AMBER)
    c.rect(0, 15, 16, 16, HULL[0])
    c.rect(2, 4, 14, 14, STEEL[0])
    for y in (6, 9, 12):
        c.rect(3, y, 13, y + 1, STEEL[2])
    return c.image()


def depot_top(size):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, HULL[2])
    c.rect(2, 2, 14, 14, STEEL[0])
    c.rect(3, 3, 13, 13, STEEL[2])
    c.rect(7, 3, 9, 13, AMBER)
    c.rect(3, 7, 13, 9, AMBER)
    return c.image()


def command_tiles(size=16):
    return {
        "command_post_side": post_side(size), "command_post_top": post_top(size),
        "work_depot_side": depot_side(size), "work_depot_top": depot_top(size),
    }


def command_blocks():
    """Entries without the base: prefix."""
    def entry(name):
        faces = {"side": f"{name}_side", "up": f"{name}_top", "down": f"{name}_top"}
        return {"feature": "factory", "model": "faces", "faces": faces}

    return {name: entry(name) for name in ("command_post", "work_depot")}
