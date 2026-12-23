"""Work stations of the wafer plant, one block to the metre: crystal puller, wire saw, wash bench, implanter,
tube furnace, exposure machine, etch cluster. Switchgear and operator desks are the shared cabinets, not part of these."""
import math

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, slide, spin, swell, swing

RUN = ["run"]


def cabinet(x0, y0, z0, x1, y1, z1, tex="white", foot=3):
    """A clean-room cabinet: dark plinth, pale body, a seam every block, a dark cap."""
    out = [box(x0 + 1, y0, z0 + 1, x1 - 1, y0 + foot, z1 - 1, "graphite"), box(x0, y0 + foot, z0, x1, y1 - 1.5, z1, tex),
           box(x0 + .6, y1 - 1.5, z0 + .6, x1 - .6, y1, z1 - .6, "graphite")]
    n = round((x1 - x0) / 16)
    for i in range(1, n):
        x = x0 + (x1 - x0) * i / n
        out.append(box(x - .25, y0 + foot + 1, z0 - .2, x + .25, y1 - 3, z1 + .2, "gray"))
    return out


def console(x, y, z):
    """A screen and keyboard on the front face at (x, z)."""
    return [box(x, y, z - 1.4, x + 11, y + 8, z, "graphite"), box(x + .8, y + .8, z - 1.7, x + 10.2, y + 7.2, z - 1.3, "screen", glow=True),
            box(x + .5, y - 4, z - 4.5, x + 10.5, y - 3, z, "gray", up="board")]


def pods(xs, y, z):
    """Load ports: a shelf with a wafer pod on each, in front of the face at `z`."""
    out = []
    for x in xs:
        out += [box(x - 6, y - 2, z - 9, x + 6, y, z, "graphite"), box(x - 5, 3, z - 6, x + 5, y - 2, z, "gray"),
                box(x - 4.6, y, z - 8.2, x + 4.6, y + 8, z - .6, "lamp_amber"), box(x - 5, y + 8, z - 8.6, x + 5, y + 9.2, z - .4, "graphite"),
                box(x - 1.6, y + 9.2, z - 5.4, x + 1.6, y + 10.4, z - 3.4, "bright"),
                *[box(x - 3.6, y + 1.2 + 1.6 * k, z - 8.5, x + 3.6, y + 1.7 + 1.6 * k, z - 8, "graphite") for k in range(4)]]
    return out


def crystal_puller():
    """A single crystal climbs out of a glowing melt inside an open mast. 4 x 9 x 4."""
    c = (32, 0, 33)
    ring = lambda r, a, b, tex, **k: drum("y", c, r, (a, b), tex, sides=20, **k)
    solids = [
        box(0, 0, 0, 64, 4, 64, "graphite"), box(1, 4, 1, 63, 4.6, 63, "gray"), box(0, 4, 0, 64, 4.8, 2, "hazard"),
        ring(27, 4.6, 40, "bright", hollow=21), ring(28.4, 8, 10.5, "steel", hollow=26), ring(28.4, 34, 37, "steel_rivet", hollow=26),
        ring(21.2, 4.6, 26, "ceramic", hollow=17), ring(17, 4.6, 20, "graphite"),
        ring(28.6, 40, 43, "steel_rivet", hollow=12), ring(22, 43, 48, "bright", hollow=11.5), ring(16, 48, 52, "steel", hollow=11),
        # head of the mast
        box(16, 122, 19, 48, 126, 49, "graphite"), box(19, 126, 22, 45, 138, 46, "white"), box(18.6, 129, 21.6, 45.4, 130.4, 46.4, "cyan", glow=True),
        # cables and cooling water down the back
        drum("y", (55, 0, 60), 2, (4, 120), "copper", sides=10), drum("y", (60, 0, 60), 2, (4, 112), "steel", sides=10), box(42, 116, 57, 62, 120, 62, "graphite"),
    ]
    for x in (18, 46):
        for z in (19, 47):
            solids += [box(x - 1.6, 46, z - 1.6, x + 1.6, 122, z + 1.6, "steel")]
    for y in (68, 95):
        solids += [box(16, y, 18, 48, y + 2, 20.2, "gray"), box(16, y, 45.8, 48, y + 2, 48, "gray"), box(16, y, 18, 18.2, y + 2, 48, "gray"), box(45.8, y, 18, 48, y + 2, 48, "gray")]
    # porthole into the hot zone
    port = group([drum("z", (32, 24, 0), 6, (4.5, 8), "steel", hollow=4.2, sides=12)])
    glow = group([drum("z", (32, 24, 0), 4.2, (5.6, 6.4), "hot", sides=12, glow=True), ring(16.8, 20, 21, "hot", glow=True), ring(11, 47, 47.4, "fire", glow=True)], when=RUN)
    # the crystal: neck, shoulder, body; it turns while it climbs, then the next one starts
    climb = curve(24, [(0, -58), (21, 0), (22.5, 0), (24, 0)])
    grow = swell((32, 60, 33), curve(24, [(0, 1), (22.4, 1), (23, 0), (24, 0)]))
    boule = group([drum("y", c, 1, (112, 122), "bright", sides=8), drum("y", c, 4, (109, 112), "steel", sides=12), drum("y", c, 6.4, (106, 109), "steel", sides=16),
                   drum("y", c, 8, (62, 106), "steel", sides=20), drum("y", c, 6, (59, 62), "hot", sides=16, glow=True)],
                  spin("y", c, 6), slide((0, 1, 0), climb), grow, when=RUN)
    drive = group([drum("y", c, 6, (138, 142), "graphite", "cyan", sides=8)], spin("y", c, 3), when=RUN)
    return rig((4, 9, 4), group(solids), port, glow, boule, drive, lamp(44, 122, 24))


def wire_saw():
    """A crystal sinks through a web of running wire and comes out as a loaf of slices. 4 x 4 x 4."""
    solids = [
        box(0, 0, 4, 64, 4, 64, "graphite"), box(0, 4, 5, 64, 16, 64, "white"), box(3, 16, 10, 61, 17, 58, "steel"), box(4, 6, 4.4, 60, 13, 5.1, "vent_white"),
        box(0, 16, 58, 64, 58, 64, "white"), box(0, 57, 5, 64, 62, 64, "white"), box(1, 62, 6, 63, 64, 63, "graphite"),
        *[box(x, 16, z, x + 4, 57, z + 4, "white") for x in (0, 60) for z in (5, 54)],
        box(0, 58.6, 4.6, 64, 59.6, 5.2, "cyan", glow=True), box(6, 56, 14, 58, 57, 16, "light", glow=True), box(28, 43, 27, 36, 57, 35, "gray"),
        *[box(x, 17, z, x + 3, 32, z + 4, "gray") for x in (5, 56) for z in (8, 52)],
    ]
    rolls = [group([drum("z", (x, 29, 0), 7, (11, 53), "coil_across", "steel", sides=16)], spin("z", (x, 29, 32), 1), when=RUN) for x in (13, 51)]
    idle = [group([drum("z", (x, 29, 0), 6.9, (11, 53), "coil_across", "steel", sides=16)]) for x in (13, 51)]
    web = group([box(13, 35.6, z, 51, 35.9, z + .5, "bright") for z in [14 + 2 * k for k in range(18)]])
    sink = slide((0, 1, 0), curve(16, [(0, 0), (12, -17), (13.4, -17), (15, 0), (16, 0)]))
    loaf = group([drum("z", (32, 46, 0), 7.6, (14, 48), "steel", "bright", sides=20), box(24.5, 53, 14, 39.5, 56, 48, "graphite")], sink)
    spray = puffs((32, 36, 18), 5, 4, 1.6, 1, "puff", (0, 2)) + puffs((32, 36, 40), 5, 4, 1.6, 1, "puff", (0, 2))
    return rig((4, 4, 4), group(solids), web, idle, rolls, loaf, spray, lamp(56, 59, 30))


def wash_bench():
    """Two baths of the wash line; its crane dips a rack of wafers in each. Stations stand end to end. 4 x 4 x 4."""
    mids, t = (16, 48), 8.0
    solids = [
        *cabinet(0, 0, 8, 64, 20, 64), box(0, 20, 56, 64, 60, 64, "white"), box(0, 59, 34, 64, 63, 64, "white"), box(2, 58, 36, 62, 59, 40, "light", glow=True),
        box(0, 48, 53, 64, 51, 56, "steel"), box(0, 20, 8, 64, 21, 12, "gray"), box(0, 60.4, 33.6, 64, 61.6, 34.2, "cyan", glow=True),
        drum("x", (0, 30, 54), 1.4, (0, 64), "copper", sides=10), drum("x", (0, 35, 54), 1.4, (0, 64), "steel", sides=10),
    ]
    baths = []
    for k, x in enumerate(mids):
        solids += [box(x - 12, 20, 14, x + 12, 23, 15.5, "bright"), box(x - 12, 20, 42.5, x + 12, 23, 44, "bright"), box(x - 12, 20, 14, x - 10.5, 23, 44, "bright"),
                   box(x + 10.5, 20, 14, x + 12, 23, 44, "bright"), box(x - 9, 8, 7.5, x + 9, 16, 8.1, "vent_white")]
        baths.append(box(x - 10.5, 20.2, 15.5, x + 10.5, 21.6, 42.5, "cyan" if k else "violet", glow=True))
    travel = slide((1, 0, 0), curve(t, [(0, 0), (3, 0), (4, 32), (7, 32), (t, 0)], ease=True))
    plunge = slide((0, 1, 0), curve(t, [(0, 0), (.8, -13), (2.2, -13), (3, 0), (4, 0), (4.8, -13), (6.2, -13), (7, 0), (t, 0)], ease=True))
    trolley = group([box(9, 46, 49, 23, 53, 54, "graphite"), box(11, 53, 27, 21, 55, 53, "gray"), box(10, 47.5, 48.6, 22, 48.5, 49, "lamp_amber", glow=True)], travel)
    rack = group([box(15, 40, 28, 17, 54, 30.5, "bright"), box(8.5, 38.5, 20, 23.5, 40, 37, "bright"), box(9, 28, 20, 10, 39, 37, "bright"), box(22, 28, 20, 23, 39, 37, "bright"),
                  *[drum("x", (0, 32, 28.5), 6.4, (11 + 1.7 * n, 11.7 + 1.7 * n), "steel", sides=16) for n in range(6)]], plunge, travel)
    mist = [p for x in mids for p in puffs((x, 23, 29), 14, 3, 4, 1.8, "puff", (2, 0))]
    return rig((4, 4, 4), group(solids), group(baths), trolley, rack, mist, lamp(58, 59, 50))


def implanter():
    """A violet beam runs through ringed magnets and rakes a turning wheel of wafers. 6 x 5 x 6."""
    beam = (0, 36, 50)
    solids = [
        box(0, 0, 8, 96, 4, 96, "graphite"), box(0, 4, 8, 96, 4.8, 10, "hazard"),
        # ion source: a caged tank on insulators
        box(2, 4, 28, 26, 14, 74, "gray"), *[drum("y", (x, 0, z), 3, (14, 24), "ceramic", "copper", sides=12) for x in (7, 21) for z in (34, 66)],
        box(3, 24, 31, 25, 54, 71, "white"), box(5, 28, 30.5, 23, 44, 31.1, "vent_white"), box(3, 48, 30.6, 25, 49.4, 31.2, "violet", glow=True),
        *[drum("y", (14, 0, z), 3, (54, 66), "ceramic", "copper", sides=12) for z in (42, 58)], box(4, 4, 80, 92, 40, 92, "gray"), box(10, 12, 79.4, 60, 30, 80.2, "vent"),
        # end station
        *cabinet(74, 4, 40, 96, 72, 80), *pods([85], 26, 40), box(74, 64, 39.6, 96, 65.4, 40.2, "cyan", glow=True), box(78, 44, 39.4, 92, 56, 40.2, "screen", glow=True),
        drum("x", beam, 5, (25, 75), "bright", sides=16),
    ]
    for x in (36, 58):
        solids += [drum("x", beam, 15, (x - 5, x + 5), "coil", "copper", hollow=6, sides=20), drum("x", beam, 16.6, (x - 7, x - 5), "graphite", hollow=5.4, sides=20),
                   drum("x", beam, 16.6, (x + 5, x + 7), "graphite", hollow=5.4, sides=20), box(x - 7, 4, 40, x + 7, 21, 60, "green_rivet")]
    glow = [group([drum("x", beam, 9, (x - 1.2, x + 1.2), "violet", hollow=7.4, sides=16, glow=True)],
                  swell((x, 36, 50), curve(1.2, [(0, .86), (.6, 1.02), (1.2, .86)], phase=.4 * k)), when=RUN) for k, x in enumerate((47, 68))]
    # wheel in an open bay in front of the beam line
    hub = (0, 36, 30)
    bay = group([box(56, 4, 14, 74, 8, 40, "gray"), box(66, 8, 26, 72, 34, 34, "steel")])
    wheel = group([drum("x", hub, 4, (62, 74), "graphite", "cyan", sides=12), drum("x", hub, 20, (67, 69), "steel", sides=24),
                   *[drum("x", (0, 36 + 14 * math.cos(a), 30 + 14 * math.sin(a)), 4.4, (66, 67), "bright", sides=14) for a in [math.tau * k / 8 for k in range(8)]]],
                  spin("x", (68, 36, 30), 2.4), when=RUN)
    rest = group([drum("x", hub, 19.8, (67.1, 68.9), "steel", sides=24)])
    return rig((6, 5, 6), group(solids), bay, rest, wheel, glow, lamp(90, 72, 60))


def tube_furnace():
    """A rack of wafers rises into a glowing tube; tubes stand side by side. 3 x 7 x 5."""
    c = (24, 0, 38)
    solids = [
        box(0, 0, 8, 48, 4, 80, "graphite"), *cabinet(0, 4, 58, 48, 112, 80), *[box(x, 4, z, x + 3, 108, z + 4, "white") for x in (0, 45) for z in (16, 54)], box(0, 106, 16, 48, 112, 58, "white"),
        box(0, 108, 15.6, 48, 109.4, 16.2, "lamp_amber", glow=True), *pods([24], 20, 17), box(5, 40, 57.4, 13, 54, 58.2, "screen", glow=True), box(3, 60, 57.4, 9, 90, 58.2, "vent_white"),
        drum("x", (0, 103, 52), 1.8, (0, 48), "steel", sides=10), drum("x", (0, 103, 47), 1.4, (0, 48), "copper", sides=10),
        drum("y", c, 15, (60, 98), "ceramic", hollow=10.5, sides=20), drum("y", c, 16, (58, 61), "steel_rivet", hollow=10, sides=20), drum("y", c, 16, (97, 101), "steel_rivet", sides=20),
        *[drum("y", c, 15.5, (y, y + 1.6), "copper", hollow=14, sides=20) for y in (68, 76, 84, 92)], box(22.6, 4, 52, 25.4, 60, 55, "bright"), box(0, 56, 53, 48, 59, 58, "gray"),
    ]
    heat = group([drum("y", c, 15.4, (y, y + 1.4), "hot", hollow=14.2, sides=20, glow=True) for y in (64.5, 72.5, 80.5, 88.5)] + [drum("y", c, 10.4, (60.4, 61), "fire", sides=16, glow=True)], when=RUN)
    rise = slide((0, 1, 0), curve(20, [(0, 0), (4, 36), (14, 36), (18, 0), (20, 0)], ease=True))
    boat = group([box(14, 14, 34, 34, 16, 55, "graphite"), drum("y", c, 9.4, (16, 18), "ceramic", sides=16), *[drum("y", c, 7.6, (20 + 3 * n, 20.8 + 3 * n), "steel", sides=16) for n in range(10)],
                  *[box(24 + dx - .5, 18, 38 + dz - .5, 24 + dx + .5, 51, 38 + dz + .5, "ceramic") for dx, dz in ((8, 0), (-8, 0), (0, 8))]], rise)
    return rig((3, 7, 5), group(solids), heat, boat, lamp(40, 106, 24))


def exposure_machine():
    """Light flashes down a lens column onto a wafer that hops from field to field. 5 x 5 x 5."""
    c = (36, 0, 44)
    solids = [
        box(0, 0, 8, 80, 4, 80, "graphite"), box(0, 4, 14, 10, 74, 80, "white"), box(62, 4, 14, 80, 74, 80, "white"), box(10, 4, 68, 62, 74, 80, "white"), box(0, 70, 14, 80, 77, 80, "white"),
        box(1, 77, 15, 79, 79, 79, "graphite"), box(0, 68, 13.6, 80, 69.4, 14.2, "cyan", glow=True), box(10, 4, 16, 62, 16, 68, "gray", up="graphite"), box(12, 66, 20, 60, 67, 23, "lamp_amber", glow=True),
        *pods([71], 24, 14), box(65, 44, 13.4, 77, 56, 14.2, "screen", glow=True),
        # the beam duct from the light source in the back wall
        box(28, 58, 54, 44, 66, 69, "white"), box(27.6, 61, 54.4, 44.4, 62.4, 68, "violet", glow=True),
        # lens column
        *[drum("y", c, r, (a, b), t, sides=20) for r, a, b, t in ((15, 58, 70, "graphite"), (12, 50, 58, "bright"), (13, 48.6, 50, "brass"), (10, 38, 48.6, "bright"), (11, 36.6, 38, "brass"), (7, 30, 36.6, "graphite"))],
        *[box(x - 2, 16, 62, x + 2, 66, 66, "steel") for x in (16, 56)],
    ]
    step = curve(8, [(t, x) for k, x in enumerate((-8, 0, 8, 8, 0, -8, -8, -8)) for t in (k + .3 if k else 0, k + 1)][:-1] + [(8, -8)])
    down = curve(8, [(0, -6), (3, -6), (3.3, 6), (7, 6), (7.3, -6), (8, -6)])
    stage = [group([box(18, 16, 26, 54, 18.5, 62, "bright")], slide((0, 0, 1), down)),
             group([box(22, 18.5, 30, 50, 21, 58, "gray"), drum("y", c, 11, (21, 21.8), "violet", "steel", sides=24)], slide((1, 0, 0), step), slide((0, 0, 1), down))]
    flash = group([drum("y", c, 3, (22, 30), "light", sides=10, glow=True)], swell((36, 30, 44), curve(1, [(0, 0), (.4, 0), (.45, 1), (.85, 1), (.9, 0), (1, 0)])), when=RUN)
    return rig((5, 5, 5), group(solids), stage, flash, lamp(8, 74, 24))


def etch_cluster():
    """A robot feeds two plasma chambers from the load ports in front. Stations stand side by side. 4 x 4 x 6."""
    c, z = (32, 0, 47), 78
    solids = [
        box(0, 0, 6, 64, 3, 96, "graphite"), *cabinet(0, 3, 14, 64, 25, 32), *pods([16, 48], 14, 14), box(0, 21, 13.6, 64, 22, 14.2, "cyan", glow=True),
        box(26, 25, 22, 38, 34, 24, "graphite"), box(27, 26, 21.6, 37, 33, 22.2, "screen", glow=True), drum("y", c, 16, (3, 26), "white", sides=8), drum("y", c, 16.6, (26, 28), "steel_rivet", hollow=13, sides=8),
        # gas main over the chambers, running on into the next station
        box(0, 53, z - 5, 64, 59, z + 5, "steel"), box(0, 59, z - 3, 64, 61, z + 3, "lamp_amber"), *[box(x, 3, 90, x + 3, 53, 94, "gray") for x in (1, 60)], box(0, 50, 90, 64, 53, 94, "gray"),
    ]
    glows = []
    for k, x in enumerate((16, 48)):
        at = (x, 0, z)
        solids += [drum("y", at, 14, (3, 24), "gray", sides=16), drum("y", at, 15, (24, 27), "steel_rivet", sides=16), drum("y", at, 11, (31, 40), "white", sides=16), drum("y", at, 12, (40, 43), "graphite", sides=16),
                   drum("y", at, 2.4, (43, 54), "copper", sides=10), box(x - 5, 43, z - 5, x + 5, 47, z + 5, "graphite"), drum("y", at, 10, (27, 31), "graphite", hollow=8, sides=16)]
        glows.append(group([drum("y", at, 12, (27.4, 30.6), "cyan" if k else "violet", hollow=10.2, sides=16, glow=True)], swell((x, 29, z), curve(2, [(0, .9), (1, 1.04), (2, .9)], phase=.8 * k)), when=RUN))
    turn = swing("y", c, curve(12, [(0, 0), (1, 152), (3, 152), (4, 0), (6, 0), (7, -152), (9, -152), (10, 0), (12, 0)], ease=True))
    arm = group([drum("y", c, 5, (26, 32), "graphite", "cyan", sides=14), box(30.4, 30, 30, 33.6, 32, 47, "bright"), box(29, 32, 26, 35, 32.8, 34, "gray"), drum("y", (32, 0, 29), 5, (32.8, 33.6), "steel", sides=16)], turn)
    return rig((4, 4, 6), group(solids), glows, arm, lamp(58, 25, 26))


RIGS = {"crystal_puller": crystal_puller, "wire_saw": wire_saw, "wash_bench": wash_bench, "implanter": implanter,
        "tube_furnace": tube_furnace, "exposure_machine": exposure_machine, "etch_cluster": etch_cluster}
BLOCKS = {
    "crystal_puller_t5": "crystal_puller", "wafer_saw_t5": "wire_saw", "wafer_saw_t6": "wire_saw", "wafer_saw_t7": "wire_saw",
    "wafer_cleaner_t5": "wash_bench", "wafer_implanter_t5": "implanter", "film_coater_t5": "tube_furnace",
    "wafer_stepper_t5": "exposure_machine", "wafer_stepper_t6": "exposure_machine", "wafer_stepper_t7": "exposure_machine",
    "wafer_etcher_t5": "etch_cluster", "wafer_etcher_t6": "etch_cluster", "wafer_etcher_t7": "etch_cluster",
}
CELLS = "shape"
