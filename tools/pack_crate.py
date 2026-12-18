"""The storage chest in the dark-tech style: a black-steel crate with a pearl
lid band, corner brackets and a latch with a small status light. Drawn in design
units on a Canvas, so any tile size works. Texture names keep the chest keys."""
from pack_canvas import Canvas
from pack_palette import RAMPS, TILE

HULL, PEARL, AMBER = RAMPS["hull"], RAMPS["pearl"], RAMPS["amber"]


def _body(c):
    c.rect(0, 0, 16, 16, HULL[1])
    c.rect(0, 0, 16, 1, HULL[0])
    c.rect(0, 15, 16, 16, HULL[0])
    c.rect(0, 0, 1, 16, HULL[0])
    c.rect(15, 0, 16, 16, HULL[0])
    c.rect(1, 1, 15, 2, HULL[3])  # lit top edge
    c.rect(0, 6, 16, 7, HULL[0])  # the seam between lid and base
    c.rect(0, 7, 16, 8, HULL[2])
    for x, y in ((1, 1), (13, 1), (1, 13), (13, 13)):  # corner brackets
        c.rect(x, y, x + 2, y + 2, PEARL[2])
        c.pixel(x, y, PEARL[4])


def chest_front(size):
    c = Canvas(size)
    _body(c)
    c.rect(2, 3, 14, 5, PEARL[3])  # pearl lid band
    c.rect(2, 5, 14, 6, PEARL[1])
    c.rect(6, 6, 10, 11, HULL[0])  # latch plate
    c.rect(7, 7, 9, 10, PEARL[3])
    c.rect(7, 7, 9, 8, PEARL[4])
    c.pixel(7, 12, AMBER[3])  # status light
    c.pixel(8, 12, AMBER[4])
    c.bloom(0.3, 150)
    return c.image()


def chest_side(size):
    c = Canvas(size)
    _body(c)
    c.rect(2, 3, 14, 5, PEARL[3])
    c.rect(2, 5, 14, 6, PEARL[1])
    for x in (4, 8, 12):  # vent ribs on the base
        c.rect(x, 9, x + 1, 13, HULL[0])
    return c.image()


def chest_top(size):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, HULL[2])
    c.rect(0, 0, 16, 1, HULL[0])
    c.rect(0, 15, 16, 16, HULL[0])
    c.rect(0, 0, 1, 16, HULL[0])
    c.rect(15, 0, 1 + 15, 16, HULL[0])
    c.rect(2, 2, 14, 14, HULL[1])
    c.rect(3, 3, 13, 4, HULL[3])
    c.rect(7, 7, 9, 9, PEARL[3])  # a small recessed handle plate
    return c.image()


def crate_tiles(size=TILE):
    return {"chest_front": chest_front(size), "chest_side": chest_side(size), "chest_top": chest_top(size)}
