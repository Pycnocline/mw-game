"""Stations of the waterworks, one block to the metre: round settling tank with a creeping scraper bridge,
aeration basin with surface rotors, filter vessels, sludge press and waste liquor evaporator.
Pools keep a concrete rim, so cabinets can stand against any side."""

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, slide, spin
from pack_rigs_chip import RUN, cabinet, console

STILL = ["idle", "fault"]


def rail(x0, y, z0, x1, z1, step=14):
    """A handrail along one line of a walkway: posts, a knee rail and a top rail."""
    along = x1 - x0 > z1 - z0
    n = max(1, round((x1 - x0 if along else z1 - z0) / step))
    posts = [(x0 + (x1 - x0) * i / n, z0) if along else (x0, z0 + (z1 - z0) * i / n) for i in range(n + 1)]
    out = [box(x - .7, y, z - .7, x + .7, y + 14, z + .7, "lamp_amber") for x, z in posts]
    for h in (7, 13):
        out.append(box(x0, y + h, z0 - .5, x1, y + h + 1, z0 + .5, "lamp_amber") if along
                   else box(x0 - .5, y + h, z0, x0 + .5, y + h + 1, z1, "lamp_amber"))
    return out


def moving(solids, *ops):
    """The same parts twice: turning while the station runs, standing still otherwise."""
    return [group(solids, *ops, when=RUN), group(solids, when=STILL)]


def settler():
    """Dirty water creeps outward from the middle, mud sinks and is raked to a pit. 9 x 3 x 9."""
    c = (72, 0, 72)
    ring = lambda r, a, b, tex, **k: drum("y", c, r, (a, b), tex, sides=28, **k)
    solids = [box(0, 0, 0, 144, 3, 144, "graphite"), ring(71, 3, 26, "stone", hollow=64), ring(72, 24, 28, "white", hollow=63),
              ring(64, 3, 19, "slurry"), ring(63.9, 19, 20, "water"), ring(58, 19, 24, "bright", hollow=56.6),
              drum("y", c, 13, (14, 27), "white", hollow=11.6, sides=16), drum("y", c, 11.6, (14, 20.6), "slurry", sides=16),
              drum("y", c, 4, (14, 34), "steel", sides=12), drum("y", c, 7, (34, 37), "graphite", sides=12)]
    # corner blocks carry pipes and the switch desk
    solids += [box(x, 3, z, x + 18, 20, z + 18, "gray") for x in (1, 125) for z in (1, 125)]
    solids += [*console(4, 24, 4), box(4, 20, 3, 16, 24, 8, "gray"), drum("z", (134, 12, 0), 5, (0, 24), "cyan", sides=12),
               drum("z", (134, 12, 0), 6.4, (0, 3), "steel", sides=12), drum("z", (10, 12, 0), 5, (120, 144), "green", sides=12),
               drum("z", (10, 12, 0), 6.4, (141, 144), "steel", sides=12)]
    bridge = [box(70, 31, 66, 142, 33, 78, "vent"), box(70, 29, 66, 142, 32, 68, "steel"), box(70, 29, 76, 142, 32, 78, "steel"),
              box(134, 28, 64, 142, 40, 80, "white"), drum("x", (0, 30, 67), 2.4, (135, 139), "graphite", sides=10), drum("x", (0, 30, 77), 2.4, (135, 139), "graphite", sides=10),
              *rail(74, 33, 66.8, 132, 66.8), *rail(74, 33, 77.2, 132, 77.2),
              box(84, 18, 71, 128, 21.5, 73, "graphite"), *[box(x, 20, 71.2, x + 1.6, 31, 72.8, "steel") for x in (86, 106, 124)]]
    return rig((9, 3, 9), group(solids), *moving(bridge, spin("y", c, 48)), lamp(134, 20, 134))


def aerator():
    """Blown air and two spinning rotors whip the water white. 12 x 3 x 6."""
    w, d = 192, 96
    solids = [box(0, 0, 0, w, 3, d, "graphite"), box(1, 3, 1, w - 1, 26, 7, "stone"), box(1, 3, d - 7, w - 1, 26, d - 1, "stone"),
              box(1, 3, 7, 7, 26, d - 7, "stone"), box(w - 7, 3, 7, w - 1, 26, d - 7, "stone"), box(7, 3, 7, w - 7, 20, d - 7, "slurry", up="water"),
              box(93, 3, 7, 99, 24, d - 7, "stone"), *[box(a, 25, b, e, 28, f, "white") for a, b, e, f in ((0, 0, w, 8), (0, d - 8, w, d), (0, 8, 8, d - 8), (w - 8, 8, w, d - 8))],
              # air mains down both long walls, with a dropper every two metres
              drum("x", (0, 31, 4), 2.6, (6, w - 6), "bright", sides=10), drum("x", (0, 31, d - 4), 2.6, (6, w - 6), "bright", sides=10)]
    for x in range(16, w - 8, 32):
        solids += [box(x, 18, 7, x + 2, 32, 9, "bright"), box(x, 18, d - 9, x + 2, 32, d - 7, "bright")]
    solids += [box(4, 28, 40, w - 4, 30, 56, "vent"), *rail(8, 30, 40.8, w - 8, 40.8, 22), *rail(8, 30, 55.2, w - 8, 55.2, 22), *console(88, 12, 3.5)]
    groups = []
    for x in (56, 136):
        for z in (24, 72):
            at = (x, 0, z)
            solids += [box(x - 5, 26, z - 5, x + 5, 28, z + 5, "graphite"), box(x - 5, 28, z - 5, x + 5, 43, z + 5, "white"), box(x - 3.5, 43, z - 3.5, x + 3.5, 45, z + 3.5, "graphite"),
                       box(x - 2, 28, min(z, 48), x + 2, 30, max(z, 48), "steel")]
            blades = [box(x - 13, 19, z - 1.2, x + 13, 23, z + 1.2, "steel"), box(x - 1.2, 19, z - 13, x + 1.2, 23, z + 13, "steel"), drum("y", at, 3, (18, 28), "steel", sides=10)]
            foam = [drum("y", at, 16, (20, 20.8), "froth", sides=16)]
            groups += [*moving(blades, spin("y", at, 1.6)), group(foam, spin("y", at, 6), when=RUN), puffs((x, 21, z), 9, 4, 1.6, 4, "froth", (2, 1))]
    return rig((12, 3, 6), group(solids), *groups, lamp(4, 28, 4))


def filters():
    """Three pressure vessels of filter coke in a row, fed from one header. 9 x 6 x 5."""
    solids = [box(0, 0, 0, 144, 4, 80, "graphite"), box(2, 4, 2, 142, 4.6, 78, "gray"),
              drum("x", (0, 20, 10), 5, (4, 140), "green", sides=12), drum("x", (0, 34, 10), 4, (4, 140), "cyan", sides=12),
              *[drum("x", (0, y, 10), 6.4, (a, a + 3), "steel", sides=12) for y in (20, 34) for a in (3, 46, 94, 138)]]
    for x in (26, 72, 118):
        c = (x, 0, 48)
        solids += [drum("y", c, 20, (16, 72), "white", sides=20), drum("y", c, 16, (72, 79), "white", sides=20), drum("y", c, 9, (79, 84), "bright", sides=16),
                   drum("y", c, 16, (10, 16), "white", sides=20), drum("y", c, 20.8, (20, 23), "steel_rivet", hollow=19.6, sides=20), drum("y", c, 20.8, (64, 67), "steel_rivet", hollow=19.6, sides=20),
                   *[box(x + a, 4.6, 48 + b, x + a + 4, 18, 52 + b, "graphite") for a in (-16, 12) for b in (-16, 12)],
                   drum("z", (x, 20, 0), 3.4, (10, 30), "green", sides=10), drum("z", (x, 34, 0), 3, (10, 30), "cyan", sides=10),
                   drum("z", (x, 50, 0), 6, (26, 29), "steel", hollow=4.4, sides=14), drum("z", (x, 50, 0), 4.4, (27, 28.4), "gauge", sides=14),
                   box(x - 2, 79, 46, x + 2, 90, 50, "steel"), box(x - 8, 88, 45, x + 8, 91, 51, "steel")]
    solids += [box(4, 60, 70, 140, 62, 79, "vent"), *rail(4, 62, 78, 140, 78, 17), *[box(x, 4.6, 74, x + 3, 60, 77, "steel") for x in (4, 48, 93, 137)],
               box(24, 88, 46.5, 120, 91, 49.5, "bright"), *console(66, 48, 10)]
    solids += [box(66, 34, 9, 77, 42, 12, "gray")]
    wheels = []
    for x in (49, 95):
        at = (x, 34, 0)
        wheels += moving([drum("z", at, 5, (2, 3.4), "red", hollow=3.8, sides=12), box(x - 4.4, 33.4, 2.2, x + 4.4, 34.6, 3.2, "red"), drum("z", at, 1, (2, 8), "steel", sides=8)], spin("z", at, 16))
    return rig((9, 6, 5), group(solids), *wheels, lamp(136, 62, 72))


def press():
    """A long pack of filter plates squeezes mud into cakes that drop on a belt. 9 x 4 x 4."""
    solids = [box(0, 0, 0, 144, 4, 64, "graphite"), box(2, 4, 2, 142, 4.6, 62, "gray"),
              box(4, 4.6, 8, 18, 52, 56, "green"), box(126, 4.6, 8, 140, 52, 56, "green"), box(18, 36, 6, 126, 41, 11, "steel"), box(18, 36, 53, 126, 41, 58, "steel"),
              drum("x", (0, 34, 32), 9, (0, 6), "graphite", sides=14), drum("x", (0, 34, 32), 5, (18, 34), "bright", sides=14),
              box(20, 6, 20, 144, 10, 44, "belt"), box(20, 4.6, 18, 144, 11, 20, "steel"), box(20, 4.6, 44, 144, 11, 46, "steel"), *console(126.5, 36, 8)]
    plates = [box(50 + 5 * k, 16, 13, 53.6 + 5 * k, 50, 51, "white" if k % 2 else "ceramic") for k in range(14)]
    plates += [box(50 + 5 * k, 38, z, 53.6 + 5 * k, 43, z + 5, "graphite") for k in range(14) for z in (8.4, 50.6)]
    ram = [box(34, 14, 12, 46, 52, 52, "green"), drum("x", (0, 34, 32), 4, (26, 34), "bright", sides=14)]
    close = slide((1, 0, 0), curve(8, [(0, 0), (1.5, 4), (6, 4), (7, 0), (8, 0)], ease=True))
    cakes = [group([box(x, 10, 25, x + 9, 13, 39, "soot")], slide((1, 0, 0), curve(8, [(0, 0), (8, 24)])), when=RUN) for x in (26, 50, 74, 98)]
    drips = [puffs((70 + 26 * k, 16, 32), -5, 2, 2, 2, "slurry") for k in range(2)]
    return rig((9, 4, 4), group(solids + plates), *moving(ram, close), *cakes, *drips, lamp(8, 52, 30))


def evaporator():
    """Waste liquor boils down in a tall jacketed column; clean steam goes over the top and condenses. 6 x 11 x 5."""
    c, k = (32, 0, 42), (76, 0, 46)
    v = lambda at, r, a, b, tex, **o: drum("y", at, r, (a, b), tex, sides=20, **o)
    solids = [box(0, 0, 0, 96, 4, 80, "graphite"), box(2, 4, 2, 94, 4.6, 78, "gray"),
              v(c, 14, 14, 26, "bright"), v(c, 24, 26, 128, "white"), v(c, 19, 128, 137, "white"), v(c, 8, 137, 166, "bright"),
              *[v(c, 25.4, y, y + 4, "steel_rivet", hollow=23.6) for y in (30, 62, 94, 122)],
              v(k, 13, 20, 88, "cyan"), v(k, 14.4, 24, 27, "steel", hollow=12.8), v(k, 14.4, 80, 83, "steel", hollow=12.8), v(k, 6, 88, 162, "bright"), v(k, 7, 10, 20, "bright"),
              drum("x", (0, 166, 44), 7, (26, 82), "bright", sides=16), drum("x", (0, 166, 44), 8.4, (52, 55), "steel", sides=16),
              *[box(a, 4.6, b, a + 5, 30, b + 5, "steel") for a in (10, 49) for b in (20, 59)],
              *[box(a, 4.6, b, a + 4, 22, b + 4, "steel") for a in (64, 84) for b in (34, 54)],
              box(4, 90, 8, 60, 92, 18, "vent"), *rail(5, 92, 8.8, 60, 8.8), box(6, 4.6, 14, 8, 104, 16, "steel"), box(14, 4.6, 14, 16, 104, 16, "steel"),
              *[box(6, y, 14.6, 16, y + 1.2, 15.4, "steel") for y in range(10, 90, 6)],
              *cabinet(62, 4.6, 4, 94, 34, 18), *console(70, 20, 4), box(27, 48, 16, 37, 70, 19, "graphite"), box(29, 50, 15.4, 35, 68, 16.4, "water", glow=True)]
    glow = group([v(c, 15, 15, 17, "ember", glow=True), v(c, 15, 21, 23, "ember", glow=True)], when=RUN)
    return rig((6, 11, 5), group(solids), glow, puffs((32, 174, 44), 14, 5, 4, 6, "puff", (3, 1)), lamp(56, 92, 12))


RIGS = {"water_settler": settler, "water_aerator": aerator, "water_filter": filters, "water_press": press, "water_evaporator": evaporator}
BLOCKS = {name + "_t4": name for name in RIGS}
CELLS = "shape"
