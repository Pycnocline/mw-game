"""Voyage capsule, drill tower and cargo launcher: one-block parts that stack into one shape."""
from pack_rig_kit import box, drum, group, rig

UP = (8, 0, 8)


def _ring(radius, span, tex, hollow=0, sides=16):
    return drum("y", UP, radius, span, tex, hollow=hollow, sides=sides)


def _one(*solids):
    flat = []
    for s in solids:
        flat += s if isinstance(s, list) else [s]
    return rig((1, 1, 1), group(flat))


def console():
    """Base of the capsule: heat shield, cabin wall and the hatch with its lit panel."""
    return _one(
        _ring(5, (0, 2), "graphite"), _ring(7.6, (2, 4), "cast_rivet"), _ring(7, (4, 16), "white"),
        _ring(7.4, (13.5, 14.5), "brass"),
        box(4, 4, 0.2, 12, 13, 1.6, "steel_rivet"), box(5, 8, -0.1, 11, 12, 0.4, "screen", glow=True),
        box(5.5, 5.2, -0.1, 7, 6.6, 0.4, "lamp_green", glow=True), box(9, 5.2, -0.1, 10.5, 6.6, 0.4, "lamp_amber", glow=True),
    )


def hull():
    """Upper cabin with a porthole on every side."""
    ports = []
    for axis, near, far in (("z", 0.4, 1.4), ("z", 14.6, 15.6), ("x", 0.4, 1.4), ("x", 14.6, 15.6)):
        at = (8, 8, 0) if axis == "z" else (0, 8, 8)
        ports.append(drum(axis, at, 3.6, (near, far), "brass", hollow=2.6, sides=12))
        ports.append(drum(axis, at, 2.7, (near + .2, far - .2), "cyan", sides=12, glow=True))
    return _one(_ring(7, (0, 16), "white"), _ring(7.4, (0, 1.2), "steel_rivet"), _ring(7.4, (14.8, 16), "steel_rivet"), ports)


def nose():
    """Rounded cone in red and white with an antenna."""
    steps = [(7, "red"), (6.4, "red"), (5.5, "white"), (4.4, "white"), (3.2, "red"), (2, "red")]
    solids = [_ring(r, (i * 1.8, (i + 1) * 1.8), tex) for i, (r, tex) in enumerate(steps)]
    return _one(solids, _ring(.6, (10.8, 15), "steel"), box(7, 15, 7, 9, 16.6, 9, "lamp_red", glow=True))


def tank():
    """A banded fuel bottle; two stack into a side booster."""
    return _one(
        _ring(5.6, (0, 1), "graphite"), _ring(6.6, (1, 15), "copper"), _ring(7, (3.5, 5), "steel_rivet"),
        _ring(7, (11, 12.5), "steel_rivet"), _ring(3.5, (15, 16), "cast"),
    )


def pad():
    """Grated launch deck with hazard edges."""
    return _one(box(0, 0, 0, 16, 13, 16, "cast_rivet"), box(0, 13, 0, 16, 15, 16, "hazard"),
                box(1.5, 15, 1.5, 14.5, 16, 14.5, "vent"))


def drill():
    """Motor housing over a stepped bit that bites into the outcrop below."""
    bit = [_ring(r, (y, y + 1.6), "bright" if n % 2 else "steel", sides=8)
           for n, (r, y) in enumerate(((1, -1.6), (2, 0), (3, 1.6), (4, 3.2), (5, 4.8)))]
    return _one(bit, _ring(2.2, (6.4, 8), "graphite"), _ring(6.4, (8, 14), "red"), _ring(6.8, (9, 10), "cast_rivet"),
                _ring(3, (14, 16), "cast"))


def _braces(low, high):
    """Crossed diagonals on the four sides of a square frame."""
    out = []
    mid, half = 8, (high - low)
    for z in (low, high - .8):
        for deg in (45, -45):
            out.append(box(mid - .4, mid - half * .7, z, mid + .4, mid + half * .7, z + .8, "steel", turn=("z", deg, (mid, mid, z))))
    for x in (low, high - .8):
        for deg in (45, -45):
            out.append(box(x, mid - half * .7, mid - .4, x + .8, mid + half * .7, mid + .4, "steel", turn=("x", deg, (x, mid, mid))))
    return out


def mast():
    """Open lattice section around the drive shaft."""
    posts = [box(x, 0, z, x + 1.6, 16, z + 1.6, "cast") for x in (3, 11.4) for z in (3, 11.4)]
    rings = [box(3, y, z, 13, y + 1, z + 1.6, "cast_rivet") for y in (0, 15) for z in (3, 11.4)]
    rings += [box(x, y, 3, x + 1.6, y + 1, 13, "cast_rivet") for y in (0, 15) for x in (3, 11.4)]
    return _one(posts, rings, _braces(3, 13), _ring(1.4, (0, 16), "bright", sides=8))


def strut():
    """Outrigger jack: footplate, piston and head."""
    return _one(box(2, 0, 2, 14, 1.6, 14, "hazard"), _ring(3.4, (1.6, 7), "cast_rivet", sides=8),
                _ring(2, (7, 13), "bright", sides=8), box(4.5, 13, 4.5, 11.5, 16, 11.5, "steel_rivet"))


def cargo_console():
    """Freight desk: cabinet, slanted screen and a beacon rod."""
    return _one(
        box(1, 0, 1, 15, 8, 15, "green_rivet"), box(0.5, 8, 0.5, 15.5, 9.4, 15.5, "brass"),
        box(3, 9.4, 5, 13, 15, 6.6, "cast", turn=("x", 20, (8, 9.4, 5))),
        box(3.8, 10.2, 4.6, 12.2, 14.2, 5.2, "screen", turn=("x", 20, (8, 9.4, 5)), glow=True),
        box(12, 9.4, 11, 13, 15, 12, "steel"), box(11.5, 15, 10.5, 13.5, 16.5, 12.5, "lamp_amber", glow=True),
    )


def rail():
    """Ladder-like launch guide: two thin bars, rungs and a lit strip."""
    bars = [box(x, 0, 7, x + 1.4, 16, 9, "steel") for x in (4.5, 10.1)]
    rungs = [box(5.9, y, 7.4, 10.1, y + 1, 8.6, "cast") for y in (2, 7, 12)]
    return _one(bars, rungs, box(7.5, 0, 7.6, 8.5, 16, 8.4, "cyan", glow=True))


def pod():
    """The cargo capsule waiting on top of the launcher."""
    return _one(_ring(4, (0, 2), "graphite"), _ring(6.6, (2, 11), "copper"), _ring(7, (4, 5), "hazard"),
                _ring(7, (8.5, 9.5), "brass"), _ring(5.4, (11, 13), "white"), _ring(3.6, (13, 14.5), "white"),
                _ring(1.6, (14.5, 16), "red"))


def beacon():
    """Return beacon: tripod foot, post and a bright head."""
    return _one(_ring(6, (0, 2), "cast_rivet", sides=6), _ring(2, (2, 10), "steel", sides=8),
                _ring(4, (10, 11), "brass"), _ring(3, (11, 15), "cyan"), _ring(4, (15, 16), "brass"))


RIGS = {f"voyage_{make.__name__}": make for make in (
    console, hull, nose, tank, pad, drill, mast, strut, cargo_console, rail, pod, beacon)}
BLOCKS = {name: name for name in RIGS}
CELLS = None  # the voyage module says which cells its parts take
