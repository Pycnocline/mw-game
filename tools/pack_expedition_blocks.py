"""Look of the blocks on the fixed expedition map.

Mirrors the names in `mw_expedition::map`: three consoles, a street lamp in its dark and lit states,
and the sluice grille that blocks the service passage. Final art is the art owner's.
"""
from pack_canvas import Canvas
from pack_palette import RAMPS

HULL, STEEL, AMBER, GLOW = RAMPS["hull"], RAMPS["steel"], RAMPS["amber"], RAMPS["glow"]


def _case(size):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, HULL[2])
    c.rect(0, 0, 16, 1, HULL[3])
    c.rect(0, 15, 16, 16, HULL[0])
    return c


def depot(size):
    """A receiving desk: an amber board with three order lines over a delivery slot."""
    c = _case(size)
    c.rect(3, 2, 13, 9, AMBER[1])
    for y in (3, 5, 7):
        c.rect(4, y, 12, y + 1, AMBER[4])
    c.rect(3, 11, 13, 13, HULL[0])
    return c.image()


def pump(size):
    """A pump console: a round dial above two pipe stubs."""
    c = _case(size)
    c.rect(4, 2, 12, 10, STEEL[1])
    c.rect(5, 3, 11, 9, GLOW[0])
    c.rect(8, 4, 9, 7, GLOW[3])
    for x in (2, 11):
        c.rect(x, 12, x + 3, 15, STEEL[3])
    return c.image()


def locker(size):
    """A supply locker: two doors with handles."""
    c = _case(size)
    c.rect(2, 2, 14, 14, STEEL[1])
    c.rect(7, 2, 9, 14, HULL[0])
    c.rect(5, 7, 6, 10, STEEL[4])
    c.rect(10, 7, 11, 10, STEEL[4])
    return c.image()


def _lamp(size, lens):
    c = _case(size)
    c.rect(2, 2, 14, 14, STEEL[0])
    c.rect(3, 3, 13, 13, lens[0])
    c.rect(5, 5, 11, 11, lens[1])
    return c.image()


def lamp_off(size):
    return _lamp(size, (HULL[1], HULL[3]))


def lamp_on(size):
    return _lamp(size, (AMBER[3], AMBER[4]))


def sluice(size):
    """Vertical bars with gaps you can see the passage through."""
    c = Canvas(size)
    for x in (1, 6, 11):
        c.rect(x, 0, x + 3, 16, STEEL[1])
        c.rect(x, 0, x + 1, 16, STEEL[3])
    for y in (2, 12):
        c.rect(0, y, 16, y + 2, STEEL[0])
    return c.image()


DRAW = {"exp_depot": depot, "exp_pump": pump, "exp_locker": locker,
        "exp_lamp_off": lamp_off, "exp_lamp_on": lamp_on, "exp_sluice": sluice}


def expedition_tiles(size=16):
    return {name: draw(size) for name, draw in DRAW.items()}


def expedition_blocks():
    """Entries without the base: prefix."""
    out = {name: {"feature": "factory", "model": "faces", "faces": {"all": name}} for name in DRAW}
    out["exp_sluice"]["render"] = "cutout"
    return out
