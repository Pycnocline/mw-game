"""First-tier solar panel: a thin slab with a dark blue cell grid on top, plus the
photovoltaic crystal slice item. The panel does not glow; its slab model is a part
template, so later panel tiers only change texture names."""
from pack_canvas import Canvas
from pack_palette import RAMPS, TILE, new_tile

HULL = RAMPS["hull"]
CELL = [(10, 18, 44, 255), (18, 32, 76, 255), (28, 52, 112, 255), (52, 88, 156, 255), (122, 160, 214, 255)]
FRAME = RAMPS["steel"]


def solar_top(size):
    """A frame around a 3 x 3 grid of dark blue cells with a bright diagonal glint."""
    c = Canvas(size)
    c.rect(0, 0, 16, 16, FRAME[1])
    c.rect(0, 0, 16, 1, FRAME[3])
    c.rect(0, 15, 16, 16, FRAME[0])
    for gx in range(3):
        for gy in range(3):
            x0, y0 = 1.5 + gx * 4.5, 1.5 + gy * 4.5
            c.rect(x0, y0, x0 + 4, y0 + 4, CELL[1])
            c.rect(x0, y0, x0 + 4, y0 + 1, CELL[2])
            c.rect(x0 + 1, y0 + 1, x0 + 3, y0 + 3, CELL[0])
            c.pixel(int(x0), int(y0 + 3), CELL[3]) if gx == gy else None
    return c.image()


def solar_side(size):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, FRAME[1])
    c.rect(0, 0, 16, 3, FRAME[3])
    c.rect(0, 3, 16, 5, FRAME[2])
    c.rect(0, 13, 16, 16, FRAME[0])
    return c.image()


def solar_tiles(size=16):
    return {"solar_panel_t1_top": solar_top(size), "solar_panel_t1_side": solar_side(size)}


def slice_icon():
    """A small blue-gray crystal wafer lying on a diagonal with a lit edge."""
    img = new_tile()
    for i in range(10):
        x, y = 3 + i, 11 - i
        for w in range(3):
            img.putpixel((x, y - w + 1), CELL[4] if w == 0 else CELL[3] if w == 1 else CELL[2])
        img.putpixel((x + 1, y + 1), CELL[1])
    for x, y in ((6, 8), (9, 5)):
        img.putpixel((x, y), (230, 244, 255, 255))
    return img


def panel_icon():
    """The slab in isometric view: a lit cell-grid top above a thin frame edge."""
    img = new_tile()
    for y in range(4, 11):
        half = 2 + (y - 4) * 1 if y < 8 else 2 + (11 - y) * 1
        for x in range(8 - min(half, 7), 8 + min(half, 7)):
            cell = (x + y) % 4 == 0 or (x - y) % 4 == 0
            img.putpixel((x, y), CELL[3] if cell else CELL[2] if y < 7 else CELL[1])
    for x in range(2, 14):
        for y in (10, 11):
            if abs(x - 8) <= 6 - (y - 10):
                img.putpixel((x, y), FRAME[2] if y == 10 else FRAME[0])
    return img


def solar_icons():
    return {"solar_panel_t1": panel_icon(), "solar_crystal_slice": slice_icon()}
