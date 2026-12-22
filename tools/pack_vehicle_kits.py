"""Item icons of the whole vehicles, seen from the side with the nose to the left."""
import math

from pack_canvas import Canvas
from pack_palette import RAMPS

HULL, STEEL, COAL = RAMPS["hull"], RAMPS["steel"], RAMPS["coal"]
SKY = [(58, 96, 128, 255), (92, 144, 178, 255), (140, 194, 220, 255)]


def _disc(x, y, r):
    return [(x + r * math.cos(a * math.pi / 12), y + r * math.sin(a * math.pi / 12)) for a in range(24)]


def _wheel(c, x, y, r=2.1):
    c.poly(_disc(x, y, r), COAL[0])
    c.poly(_disc(x, y, r - 1), STEEL[3])


def _box(c, x0, y0, x1, y1, r):
    """A body panel with a light upper and a dark lower edge."""
    c.rect(x0, y0, x1, y1, r[2])
    c.rect(x0, y0, x1, y0 + 1, r[4])
    c.rect(x0, y1 - 1, x1, y1, r[1])


def kit_car(c, r):
    c.poly([(4, 8), (6, 4), (12, 4), (13, 8)], r[2])
    c.rect(6, 4, 12, 5, r[4])
    c.poly([(5.4, 8), (6.7, 5.4), (8.6, 5.4), (8.6, 8)], SKY[2])
    c.rect(9.4, 5.4, 11.8, 8, SKY[1])
    _box(c, 1, 8, 15, 12, r)
    c.rect(1, 9, 2, 10, RAMPS["glow"][3])
    _wheel(c, 4.2, 12.4)
    _wheel(c, 11.8, 12.4)


def kit_truck(c, r):
    _box(c, 1, 4, 6, 12, r)
    c.rect(2, 5.4, 4.6, 8, SKY[2])
    c.rect(6, 10, 15, 12, STEEL[1])
    c.rect(6.8, 6, 15, 10, RAMPS["wood"][2])
    c.rect(6.8, 6, 15, 7, RAMPS["wood"][4])
    for x in (9, 12):
        c.rect(x, 7, x + 0.7, 10, RAMPS["wood"][1])
    for x in (3.4, 9.6, 13.2):
        _wheel(c, x, 12.6, 1.8)


def kit_digger(c, r):
    c.poly([(11, 8), (12.2, 8), (9.6, 2.2), (8.2, 2.2)], r[1])
    c.rect(4, 1.6, 9.6, 3, r[3])
    c.rect(4.2, 3, 4.8, 5, STEEL[2])
    c.rect(3.6, 5, 5.4, 6, STEEL[4])
    _box(c, 4, 8, 14, 12, r)
    c.rect(6.4, 5, 9, 8, r[2])
    c.rect(7, 5.6, 8.6, 8, SKY[2])
    c.poly([(1, 7), (2.4, 7), (3, 13), (0.6, 13)], STEEL[3])
    c.rect(2.4, 10, 4, 11, STEEL[1])
    for x in (5.6, 9, 12.4):
        _wheel(c, x, 12.8, 1.8)


def kit_boat(c, r):
    c.rect(6, 4, 12, 5, r[4])
    c.rect(6, 5, 7, 8, r[1])
    c.rect(11, 5, 12, 8, r[1])
    c.poly([(0.6, 8), (15, 8), (14, 12.4), (4, 12.4)], r[2])
    c.poly([(0.6, 8), (15, 8), (14.8, 9.2), (1.8, 9.2)], r[4])
    c.poly([(3, 11.2), (14.3, 11.2), (14, 12.4), (4, 12.4)], r[1])
    c.rect(0, 13, 16, 14, SKY[1])
    c.rect(2, 14, 13, 15, SKY[0])


def kit_airship(c, r):
    oval = [(8 + (x - 8) * 1.45, 6 + (y - 6) * 0.82) for x, y in _disc(8, 6, 5)]
    c.poly([(12.6, 2), (15.6, 1), (15.6, 10), (12.6, 9)], r[1])
    c.poly(oval, r[2])
    c.poly([(x, min(y, 4.4)) for x, y in oval], r[4])
    c.poly([(x, max(y, 8.4)) for x, y in oval], r[1])
    c.rect(5.4, 10, 6.2, 12, HULL[2])
    c.rect(9.8, 10, 10.6, 12, HULL[2])
    _box(c, 4.4, 12, 11.6, 15, RAMPS["wood"])


def kit_plane(c, r):
    c.poly([(12, 7), (15.4, 3), (15.4, 8)], r[1])
    c.poly([(2, 7), (15, 7.4), (15, 9), (3.4, 11), (2, 10.4)], r[2])
    c.poly([(2, 7), (15, 7.4), (15, 8.2), (2, 8.2)], r[4])
    c.rect(3.4, 3, 10.6, 4.2, r[3])
    c.rect(4.6, 4.2, 5.2, 7, STEEL[2])
    c.rect(9, 4.2, 9.6, 7, STEEL[2])
    c.rect(3.4, 10, 10.6, 11.2, r[1])
    c.rect(6, 6, 8, 7.2, SKY[2])
    c.rect(0.8, 5, 1.7, 12, RAMPS["wood"][3])
    _wheel(c, 5, 13, 1.5)


KITS = ((kit_car, "copper"), (kit_truck, "teal"), (kit_digger, "amber"), (kit_boat, "wood"), (kit_airship, "pearl"),
        (kit_plane, "steel"))


def vehicle_kit_icons(size):
    """`{item name: picture}` for every whole vehicle, see `mw-vehicle-plan`."""
    out = {}
    for form, ramp in KITS:
        c = Canvas(size)
        form(c, RAMPS[ramp])
        out["vehicle_" + form.__name__] = c.image()
    return out
