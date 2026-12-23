"""Looks of the vehicle parts: seat, wheel, engine, propellers, wing, fin, balloon cloth, burner, gyroscope electric motor and the three docking ports.

Mirrors `mw_packs::vehicle`. In a facing block the -z side looks at the player who placed it, so a seat placed
from behind has its back there. Final art is the art owner's.
"""
from pack_canvas import Canvas
from pack_palette import RAMPS

HULL, STEEL, WOOD = RAMPS["hull"], RAMPS["steel"], RAMPS["wood"]
COAL, COPPER, AMBER, GLOW = RAMPS["coal"], RAMPS["copper"], RAMPS["amber"], RAMPS["glow"]
CREAM = RAMPS["pearl"]
RED = [(92, 28, 30, 255), (134, 42, 40, 255), (172, 58, 50, 255), (204, 88, 72, 255)]


def _plate(size, ramp, bolts=True):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, ramp[2])
    c.rect(0, 0, 16, 1, ramp[3])
    c.rect(0, 0, 1, 16, ramp[3])
    c.rect(0, 15, 16, 16, ramp[1])
    c.rect(15, 0, 16, 16, ramp[1])
    if bolts:
        for x in (2, 13):
            for y in (2, 13):
                c.pixel(x, y, ramp[4] if len(ramp) > 4 else ramp[3])
    return c


def _tyre(size):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, COAL[2])
    for x in range(0, 16, 4):  # tread
        c.rect(x, 0, x + 1, 16, COAL[0])
        c.rect(x + 1, 0, x + 2, 16, COAL[3])
    c.rect(0, 7, 16, 9, COAL[1])
    return c.image()


def _hub(size):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, COAL[2])
    c.rect(2, 2, 14, 14, STEEL[1])
    c.rect(3, 3, 13, 13, STEEL[3])
    for x, y in ((4, 4), (10, 4), (4, 10), (10, 10)):  # gaps between the spokes
        c.rect(x, y, x + 2, y + 2, STEEL[0])
    c.rect(6, 6, 10, 10, STEEL[4])
    c.rect(7, 7, 9, 9, COPPER[3])
    return c.image()


def _engine_side(size):
    c = _plate(size, STEEL)
    for y in (4, 7, 10):  # cooling fins
        c.rect(2, y, 14, y + 1, STEEL[0])
        c.rect(2, y + 1, 14, y + 2, STEEL[4])
    return c.image()


def _engine_front(size):
    c = _plate(size, STEEL)
    c.rect(3, 3, 13, 13, STEEL[0])
    c.rect(4, 4, 12, 12, COPPER[1])
    c.rect(5, 5, 11, 11, COPPER[2])
    c.rect(7, 4, 9, 12, COPPER[3])
    c.rect(4, 7, 12, 9, COPPER[3])
    c.rect(7, 7, 9, 9, STEEL[4])
    return c.image()


def _blade(size):
    c = Canvas(size)
    for y in range(16):
        c.rect(0, y, 16, y + 1, WOOD[(3, 2, 3, 4)[y % 4]])
    c.rect(0, 0, 16, 1, WOOD[4])
    c.rect(0, 15, 16, 16, WOOD[1])
    return c.image()


def _cloth(size):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, RED[2])
    c.rect(0, 0, 16, 3, RED[3])
    c.rect(0, 13, 16, 16, RED[1])
    c.rect(7, 0, 9, 16, CREAM[3])
    for y in range(1, 16, 3):  # stitches
        c.pixel(6, y, RED[0])
        c.pixel(9, y, RED[0])
    return c.image()


def _seat(size):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, RED[1])
    c.rect(1, 1, 15, 15, RED[2])
    for x in (5, 10):
        c.rect(x, 1, x + 1, 15, RED[1])
    c.rect(1, 1, 15, 2, RED[3])
    return c.image()


def _dash(size):
    c = _plate(size, HULL, bolts=False)
    for x, tone in ((2, GLOW[2]), (7, AMBER[3]), (12, GLOW[3])):
        c.rect(x, 5, x + 3, 9, HULL[0])
        c.rect(x, 6, x + 2, 8, tone)
    c.rect(2, 11, 14, 12, STEEL[3])
    return c.image()


def _skin(size):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, CREAM[3])
    for x in (0, 5, 10):  # ribs under the canvas
        c.rect(x, 0, x + 1, 16, CREAM[2])
    c.rect(0, 0, 16, 1, WOOD[3])
    c.rect(0, 15, 16, 16, WOOD[2])
    return c.image()


def _flame(size):
    c = Canvas(size)
    c.gradient(0, 0, 16, 16, AMBER[4], AMBER[2])
    for x, top in ((1, 6), (5, 2), (9, 5), (12, 3)):
        c.rect(x, top, x + 2, 16, AMBER[3])
    c.bloom()
    return c.image()


def _dock_front(size, ramp, outward):
    """A roller shutter with an arrow: up means goods leave here, down means they come in."""
    c = _plate(size, STEEL)
    c.rect(2, 2, 14, 14, STEEL[0])
    for y in range(3, 13, 2):  # shutter slats
        c.rect(3, y, 13, y + 1, STEEL[2])
    for i in range(4):  # arrow head, then its shaft
        y = 4 + i if outward else 11 - i
        c.rect(7 - i, y, 9 + i, y + 1, ramp[3])
    c.rect(7, 8, 9, 12, ramp[3]) if outward else c.rect(7, 4, 9, 8, ramp[3])
    return c.image()


def _dock_side(size, ramp):
    c = _plate(size, HULL)
    c.rect(0, 6, 16, 10, ramp[2])
    c.rect(0, 6, 16, 7, ramp[3])
    return c.image()


def _motor_side(size):
    """Copper windings under a steel shell."""
    c = _plate(size, STEEL)
    c.rect(2, 4, 14, 12, COPPER[0])
    for x in range(2, 14, 2):
        c.rect(x, 4, x + 1, 12, COPPER[3])
    c.rect(2, 7, 14, 9, GLOW[1])
    return c.image()


def _motor_front(size):
    c = _plate(size, STEEL)
    c.rect(3, 3, 13, 13, STEEL[0])
    c.rect(4, 4, 12, 12, COPPER[2])
    for x, y in ((4, 4), (10, 4), (4, 10), (10, 10)):  # gaps between the poles
        c.rect(x, y, x + 2, y + 2, STEEL[1])
    c.rect(6, 6, 10, 10, STEEL[4])
    c.rect(7, 7, 9, 9, GLOW[3])
    return c.image()


def _charge_front(size):
    """Two contact strips and a bolt between them."""
    c = _plate(size, STEEL)
    c.rect(2, 2, 14, 14, STEEL[0])
    for x in (3, 11):
        c.rect(x, 3, x + 2, 13, COPPER[3])
    for x, y, w in ((8, 4, 2), (7, 6, 2), (6, 7, 4), (7, 9, 2), (6, 11, 2)):
        c.rect(x, y, x + w, y + 2 if y != 7 else y + 1, AMBER[4])
    return c.image()


def vehicle_tiles(size=16):
    return {
        "vehicle_frame": _plate(size, STEEL).image(), "vehicle_brass": _plate(size, COPPER).image(),
        "vehicle_tyre": _tyre(size), "vehicle_hub": _hub(size), "vehicle_engine_side": _engine_side(size),
        "vehicle_engine_front": _engine_front(size), "vehicle_blade": _blade(size), "vehicle_cloth": _cloth(size),
        "vehicle_seat": _seat(size), "vehicle_dash": _dash(size), "vehicle_skin": _skin(size),
        "vehicle_flame": _flame(size),
        "dock_out_front": _dock_front(size, AMBER, True), "dock_out_side": _dock_side(size, AMBER),
        "dock_in_front": _dock_front(size, GLOW, False), "dock_in_side": _dock_side(size, GLOW),
        "vehicle_motor_side": _motor_side(size), "vehicle_motor_front": _motor_front(size),
        "dock_power_front": _charge_front(size), "dock_power_side": _dock_side(size, COPPER),
    }


def _box(lo, hi, tile, **faces):
    return {"from": lo, "to": hi, "faces": {"all": tile, **faces}}


def _entry(boxes, tile, front=None, **more):
    faces = {"side": tile, "front": front, "up": tile, "down": tile} if front else {"all": tile}
    return {"feature": "factory", "model": "faces", "faces": faces, "parts": {"boxes": boxes}, **more}


def _wheel():
    """A disc of stacked bars, the hub toward the placing player."""
    rows = (([5, 0], [11, 16]), ([3, 1], [13, 15]), ([1, 3], [15, 13]), ([0, 5], [16, 11]))
    out = [_box([a[0], a[1], 4], [b[0], b[1], 12], "vehicle_tyre", north="vehicle_hub", south="vehicle_hub")
           for a, b in rows]
    return out + [_box([6, 6, 2], [10, 10, 4], "vehicle_brass"), _box([6, 6, 12], [10, 10, 16], "vehicle_frame")]


def _engine():
    out = [_box([1, 0, 0], [15, 10, 16], "vehicle_engine_side", north="vehicle_engine_front", south="vehicle_engine_front")]
    out += [_box([x, 10, z], [x + 4, 14, z + 4], "vehicle_frame") for x in (2, 10) for z in (2, 10)]  # cylinders
    return out + [_box([7, 10, 1], [9, 13, 15], "vehicle_brass")]


def _motor():
    front = "vehicle_motor_front"
    return [_box([2, 1, 1], [14, 13, 15], "vehicle_motor_side", north=front, south=front),
            _box([1, 0, 3], [15, 2, 13], "vehicle_frame"), _box([5, 13, 5], [11, 15, 11], "vehicle_brass"),
            _box([6.5, 5.5, 0], [9.5, 8.5, 16], "vehicle_hub")]


def _propeller():
    return [_box([6, 6, 4], [10, 10, 16], "vehicle_frame"), _box([5, 5, 2], [11, 11, 5], "vehicle_brass"),
            _box([6.5, 0, 3], [9.5, 16, 4.5], "vehicle_blade"), _box([0, 6.5, 3], [16, 9.5, 4.5], "vehicle_blade")]


def _rotor():
    return [_box([5, 0, 5], [11, 3, 11], "vehicle_frame"), _box([7, 3, 7], [9, 11, 9], "vehicle_frame"),
            _box([6, 11, 6], [10, 14, 10], "vehicle_brass"), _box([0, 12, 6.5], [16, 13, 9.5], "vehicle_blade"),
            _box([6.5, 12, 0], [9.5, 13, 16], "vehicle_blade")]


def _core():
    return [_box([0, 0, 0], [16, 2, 16], "vehicle_frame"), _box([3, 2, 2], [13, 6, 10], "vehicle_seat"),
            _box([3, 6, 0], [13, 15, 3], "vehicle_seat"), _box([1, 2, 12], [15, 10, 16], "vehicle_dash"),
            _box([7, 9, 10], [9, 11, 12], "vehicle_brass"), _box([5, 10, 9], [11, 12, 10], "vehicle_tyre")]


def _burner():
    return [_box([2, 0, 2], [14, 7, 14], "vehicle_brass"), _box([4, 7, 4], [12, 9, 12], "vehicle_frame"),
            _box([6, 9, 6], [10, 15, 10], "vehicle_flame"), _box([5, 9, 7], [11, 12, 9], "vehicle_flame")]


def _gyro():
    ring = [([2, 2, 7], [14, 4, 9]), ([2, 12, 7], [14, 14, 9]), ([2, 4, 7], [4, 12, 9]), ([12, 4, 7], [14, 12, 9])]
    return [_box([1, 0, 1], [15, 2, 15], "vehicle_frame"), *(_box(a, b, "vehicle_brass") for a, b in ring),
            _box([5, 5, 5], [11, 11, 11], "vehicle_hub"), _box([7, 2, 7], [9, 14, 9], "vehicle_frame")]


def _dock(name):
    """A hull box with a rubber bumper round the mouth."""
    side, front, rubber = f"{name}_side", f"{name}_front", "vehicle_tyre"
    bumper = [([0, 0, 0], [16, 3, 3]), ([0, 13, 0], [16, 16, 3]), ([0, 3, 0], [3, 13, 3]), ([13, 3, 0], [16, 13, 3])]
    boxes = [_box([0, 0, 3], [16, 16, 16], side, north=front), *(_box(a, b, rubber) for a, b in bumper)]
    return _entry(boxes, side, front)


def vehicle_blocks():
    """Entries without the base: prefix."""
    return {
        "vehicle_core": _entry(_core(), "vehicle_frame", "vehicle_seat"),
        "vehicle_wheel": _entry(_wheel(), "vehicle_tyre", "vehicle_hub"),
        "vehicle_engine": _entry(_engine(), "vehicle_engine_side", "vehicle_engine_front"),
        "vehicle_propeller": _entry(_propeller(), "vehicle_blade", "vehicle_brass"),
        "vehicle_rotor": _entry(_rotor(), "vehicle_blade"),
        "vehicle_wing": _entry([_box([0, 6, 0], [16, 10, 16], "vehicle_skin")], "vehicle_skin"),
        "vehicle_fin": _entry([_box([7, 0, 0], [9, 16, 16], "vehicle_skin")], "vehicle_skin", "vehicle_blade"),
        "vehicle_envelope": {"feature": "factory", "model": "faces", "faces": {"all": "vehicle_cloth"}},
        "vehicle_burner": _entry(_burner(), "vehicle_brass", light={"color": "#ffb25a", "level": 8}),
        "vehicle_gyro": _entry(_gyro(), "vehicle_brass"),
        "dock_out": _dock("dock_out"),
        "dock_in": _dock("dock_in"),
        "vehicle_motor": _entry(_motor(), "vehicle_motor_side", "vehicle_motor_front"),
        "dock_power": _dock("dock_power"),
    }
