"""Full-size machines of the wafer plant, one block to the metre: crystal puller, wire saw, wash bench,
implanter, tube furnace, exposure machine, etch cluster."""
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
    """A single crystal climbs out of a glowing melt inside an open mast. 5 x 9 x 5."""
    c = (40, 0, 46)
    ring = lambda r, a, b, tex, **k: drum("y", c, r, (a, b), tex, sides=20, **k)
    solids = [
        box(0, 0, 0, 80, 4, 80, "graphite"), box(2, 4, 2, 78, 4.6, 78, "gray"),
        ring(27, 4.6, 40, "bright", hollow=21), ring(28.4, 8, 10.5, "steel", hollow=26), ring(28.4, 34, 37, "steel_rivet", hollow=26),
        ring(21.2, 4.6, 26, "ceramic", hollow=17), ring(17, 4.6, 20, "graphite"),
        ring(28.6, 40, 43, "steel_rivet", hollow=12), ring(22, 43, 48, "bright", hollow=11.5), ring(16, 48, 52, "steel", hollow=11),
        # head of the mast
        box(24, 122, 32, 56, 126, 62, "graphite"), box(27, 126, 35, 53, 138, 59, "white"), box(26.6, 129, 34.6, 53.4, 130.4, 59.4, "cyan", glow=True),
        # cables and cooling water down the back
        drum("y", (66, 0, 70), 2, (4, 120), "copper", sides=10), drum("y", (72, 0, 70), 2, (4, 112), "steel", sides=10),
        box(50, 116, 68, 74, 120, 72, "graphite"),
        *cabinet(60, 4.6, 3.5, 78, 46, 22), *console(63.5, 30, 3.5),
        *cabinet(2, 4.6, 2, 16, 34, 20, "gray"), box(4, 12, 1.6, 14, 28, 2.1, "vent_white"),
    ]
    for x in (26, 54):
        for z in (32, 60):
            solids += [box(x - 1.6, 46, z - 1.6, x + 1.6, 122, z + 1.6, "steel")]
    for y in (68, 95):
        solids += [box(24, y, 31, 56, y + 2, 33.2, "gray"), box(24, y, 58.8, 56, y + 2, 61, "gray"),
                   box(24, y, 31, 26.2, y + 2, 61, "gray"), box(53.8, y, 31, 56, y + 2, 61, "gray")]
    # porthole into the hot zone
    port = group([drum("z", (40, 24, 0), 6, (17.5, 21), "steel", hollow=4.2, sides=12)])
    glow = group([drum("z", (40, 24, 0), 4.2, (18.6, 19.4), "hot", sides=12, glow=True), ring(16.8, 20, 21, "hot", glow=True),
                  ring(11, 47, 47.4, "fire", glow=True)], when=RUN)
    # the crystal: neck, shoulder, body; it turns while it climbs, then the next one starts
    climb = curve(24, [(0, -58), (21, 0), (22.5, 0), (24, 0)])
    grow = swell((40, 60, 46), curve(24, [(0, 1), (22.4, 1), (23, 0), (24, 0)]))
    boule = group([drum("y", c, 1, (112, 122), "bright", sides=8), drum("y", c, 4, (109, 112), "steel", sides=12), drum("y", c, 6.4, (106, 109), "steel", sides=16),
                   drum("y", c, 8, (62, 106), "steel", sides=20), drum("y", c, 6, (59, 62), "hot", sides=16, glow=True)],
                  spin("y", c, 6), slide((0, 1, 0), climb), grow, when=RUN)
    drive = group([drum("y", c, 6, (138, 142), "graphite", "cyan", sides=8)], spin("y", c, 3), when=RUN)
    return rig((5, 9, 5), group(solids), port, glow, boule, drive, lamp(74, 46, 12))


def wire_saw():
    """A crystal sinks through a web of running wire and comes out as a loaf of slices. 6 x 4 x 4."""
    solids = [
        *cabinet(0, 0, 14, 26, 64, 64), *console(6, 34, 14), box(4, 8, 13.6, 22, 24, 14.1, "vent_white"),
        box(26, 0, 14, 96, 4, 64, "graphite"), box(26, 4, 14, 96, 16, 64, "white"), box(30, 16, 18, 92, 17, 60, "steel"),
        box(26, 16, 60, 96, 60, 64, "white"), box(90, 16, 14, 96, 60, 60, "white"), box(26, 58, 14, 96, 62, 64, "white"), box(27, 62, 15, 95, 64, 63, "graphite"),
        box(26, 56.6, 13.6, 96, 57.6, 14.2, "cyan", glow=True), box(34, 57, 24, 86, 58, 26, "light", glow=True),
        box(56, 44, 36, 64, 58, 44, "gray"), box(26, 8, 13.6, 96, 10, 14, "gray"),
        *[box(27.2, 17, z, 30, 34, z + 5, "gray") for z in (16, 57)], *[box(87, 17, z, 90, 34, z + 5, "gray") for z in (16, 57)],
    ]
    rolls = [group([drum("z", (x, 30, 0), 7, (20, 58), "coil_across", "steel", sides=16)], spin("z", (x, 30, 40), 1), when=RUN) for x in (38, 80)]
    idle = [group([drum("z", (x, 30, 0), 6.9, (20, 58), "coil_across", "steel", sides=16)]) for x in (38, 80)]
    web = group([box(38, 36.6, z, 80, 36.9, z + .5, "bright") for z in [22 + 2 * k for k in range(18)]])
    sink = slide((0, 1, 0), curve(16, [(0, 0), (12, -17), (13.4, -17), (15, 0), (16, 0)]))
    loaf = group([drum("z", (59.5, 47, 0), 7.6, (22, 56), "steel", "bright", sides=20), box(52, 54, 22, 67, 57, 56, "graphite")], sink)
    spray = puffs((59, 37, 26), 5, 4, 1.6, 1, "puff", (0, 2)) + puffs((59, 37, 48), 5, 4, 1.6, 1, "puff", (0, 2))
    return rig((6, 4, 4), group(solids), web, idle, rolls, loaf, spray, lamp(20, 64, 40))


def wash_bench():
    """A crane dips a rack of wafers through five baths in turn. 10 x 4 x 4."""
    mids = [24 + 28 * k for k in range(5)]
    solids = [
        *cabinet(0, 0, 14, 160, 20, 60), box(0, 20, 52, 160, 60, 60, "white"), box(0, 60, 40, 160, 64, 60, "white"), box(4, 59, 42, 156, 60, 46, "light", glow=True),
        box(0, 20, 14, 5, 60, 56, "white"), box(155, 20, 14, 160, 60, 56, "white"), box(5, 48, 49, 155, 51, 52, "steel"), box(5, 20, 14, 155, 21, 18, "gray"),
        drum("x", (0, 8, 62), 1.8, (4, 156), "copper", sides=10), drum("x", (0, 14, 62), 1.8, (4, 156), "steel", sides=10),
        *console(142, 34, 14), box(141, 20, 12, 155, 44, 18, "gray"),
    ]
    baths = []
    for k, x in enumerate(mids):
        solids += [box(x - 11, 20, 20, x + 11, 23, 21.5, "bright"), box(x - 11, 20, 44.5, x + 11, 23, 46, "bright"), box(x - 11, 20, 20, x - 9.5, 23, 46, "bright"),
                   box(x + 9.5, 20, 20, x + 11, 23, 46, "bright"), box(x - 8, 8, 13.5, x + 8, 16, 14.1, "vent_white")]
        baths.append(box(x - 9.5, 20.2, 21.5, x + 9.5, 21.6, 44.5, "violet" if k == 1 else "cyan", glow=True))
    beat, keys, dip = 3, [], []
    for k in range(5):
        keys += [(beat * k + (1 if k else 0), 28 * k), (beat * (k + 1), 28 * k)]
        dip += [(beat * k + (1 if k else 0), 0), (beat * k + 1.6, -13), (beat * k + 2.4, -13), (beat * (k + 1), 0)]
    travel = slide((1, 0, 0), curve(18, keys + [(18, 0)], ease=True))
    plunge = slide((0, 1, 0), curve(18, dip + [(18, 0)], ease=True))
    trolley = group([box(17, 46, 45, 31, 53, 50, "graphite"), box(19, 53, 30, 29, 55, 49, "gray"), box(18, 47.5, 44.6, 30, 48.5, 45, "lamp_amber", glow=True)], travel)
    rack = group([box(23, 40, 31, 25, 54, 33.5, "bright"), box(16.5, 38.5, 24, 31.5, 40, 41, "bright"), box(17, 28, 24, 18, 39, 41, "bright"), box(30, 28, 24, 31, 39, 41, "bright"),
                  *[drum("x", (0, 32, 32.5), 6.4, (19 + 1.7 * n, 19.7 + 1.7 * n), "steel", sides=16) for n in range(6)]], plunge, travel)
    mist = [p for x in mids[::2] for p in puffs((x, 23, 33), 14, 3, 4, 1.8, "puff", (2, 0))]
    return rig((10, 4, 4), group(solids), group(baths), trolley, rack, mist, lamp(152, 64, 50))


def implanter():
    """A violet beam runs through ringed magnets and rakes a turning wheel of wafers. 11 x 5 x 6."""
    beam = (0, 36, 50)
    solids = [
        box(0, 0, 14, 176, 4, 92, "graphite"), box(2, 4, 16, 174, 4.6, 90, "gray"),
        # ion source behind its cage
        *cabinet(4, 4.6, 26, 40, 60, 78), box(10, 60, 36, 34, 66, 68, "gray"), *[drum("y", (22, 0, z), 3, (66, 74), "ceramic", "copper", sides=12) for z in (42, 52, 62)],
        box(3.6, 30, 34, 4.2, 50, 70, "vent_white"), box(4, 52, 25.6, 40, 53.4, 26.2, "violet", glow=True),
        # end station
        *cabinet(120, 4.6, 40, 172, 74, 88), *console(150, 36, 40), *pods([130, 144], 26, 40),
        box(120, 66, 39.6, 172, 67.4, 40.2, "cyan", glow=True),
        # beam line on saddles
        drum("x", beam, 5, (40, 120), "bright", sides=16),
    ]
    for x in (52, 74, 96):
        solids += [drum("x", beam, 15, (x - 5, x + 5), "coil", "copper", hollow=6, sides=20), drum("x", beam, 16.6, (x - 7, x - 5), "graphite", hollow=5.4, sides=20),
                   drum("x", beam, 16.6, (x + 5, x + 7), "graphite", hollow=5.4, sides=20), box(x - 7, 4.6, 40, x + 7, 21, 60, "green_rivet")]
    for x in (63, 85, 107):
        solids += [box(x - 2, 4.6, 47, x + 2, 32, 53, "steel"), drum("x", beam, 7.4, (x - 1.4, x + 1.4), "steel_rivet", sides=16)]
    glow = [group([drum("x", beam, r, (x - 1.2, x + 1.2), "violet", hollow=r - 1.6, sides=16, glow=True)],
                  swell((x, 36, 50), curve(1.2, [(0, .86), (.6, 1.02), (1.2, .86)], phase=.24 * k)), when=RUN) for k, (x, r) in enumerate([(63, 9), (85, 9), (107, 9)])]
    # wheel in an open bay in front of the station
    hub = (0, 36, 30)
    bay = group([box(84, 4.6, 18, 118, 8, 40, "gray"), box(98, 8, 26, 104, 34, 34, "steel")])
    wheel = group([drum("x", hub, 4, (94, 108), "graphite", "cyan", sides=12), drum("x", hub, 20, (100, 102), "steel", sides=24),
                   *[drum("x", (0, 36 + 14 * math.cos(a), 30 + 14 * math.sin(a)), 4.4, (99, 100), "bright", sides=14) for a in [math.tau * k / 8 for k in range(8)]]],
                  spin("x", (101, 36, 30), 2.4), when=RUN)
    rest = group([drum("x", hub, 19.8, (100.1, 101.9), "steel", sides=24)])
    return rig((11, 5, 6), group(solids), bay, rest, wheel, glow, lamp(166, 74, 60))


def tube_furnace():
    """Racks of wafers rise into two glowing tubes. 6 x 7 x 5."""
    solids = [
        box(0, 0, 10, 96, 4, 80, "graphite"), *cabinet(0, 4, 56, 96, 112, 80), box(8, 90, 55.6, 88, 104, 56.1, "vent_white"),
        box(0, 4, 16, 4, 112, 56, "white"), box(92, 4, 16, 96, 112, 56, "white"), box(46, 4, 30, 50, 112, 56, "white"), box(0, 108, 16, 96, 112, 56, "white"),
        box(0, 105.6, 15.6, 96, 107, 16.2, "lamp_amber", glow=True), *pods([14, 34], 20, 18), *console(66, 26, 16), box(62, 4, 14, 80, 36, 20, "gray"),
        drum("x", (0, 100, 50), 2, (4, 92), "steel", sides=10), drum("x", (0, 96, 52), 1.6, (4, 92), "copper", sides=10),
    ]
    moving = []
    for k, x in enumerate((25, 71)):
        c = (x, 0, 38)
        solids += [drum("y", c, 15, (60, 98), "ceramic", hollow=10.5, sides=20), drum("y", c, 16, (58, 61), "steel_rivet", hollow=10, sides=20), drum("y", c, 16, (97, 100), "steel_rivet", sides=20),
                   *[drum("y", c, 15.5, (y, y + 1.6), "copper", hollow=14, sides=20) for y in (68, 76, 84, 92)], box(x - 1.4, 4, 51, x + 1.4, 60, 54, "bright")]
        moving.append(group([drum("y", c, 15.4, (y, y + 1.4), "hot", hollow=14.2, sides=20, glow=True) for y in (64.5, 72.5, 80.5, 88.5)] + [drum("y", c, 10.4, (60.4, 61), "fire", sides=16, glow=True)], when=RUN))
        rise = slide((0, 1, 0), curve(20, [(0, 0), (4, 36), (14, 36), (18, 0), (20, 0)], ease=True, phase=10 * k))
        moving.append(group([box(x - 10, 14, 34, x + 10, 16, 54, "graphite"), drum("y", c, 9.4, (16, 18), "ceramic", sides=16),
                             *[drum("y", c, 7.6, (20 + 3 * n, 20.8 + 3 * n), "steel", sides=16) for n in range(10)],
                             *[box(x + dx - .5, 18, 38 + dz - .5, x + dx + .5, 51, 38 + dz + .5, "ceramic") for dx, dz in ((8, 0), (-8, 0), (0, 8))]], rise))
    return rig((6, 7, 5), group(solids), moving, lamp(88, 112, 40))


def exposure_machine():
    """Light flashes down a lens column onto a wafer that hops from field to field. 8 x 5 x 5."""
    solids = [
        box(0, 0, 12, 128, 4, 80, "graphite"),
        # the light source and its beam duct
        *cabinet(0, 4, 40, 34, 60, 80), box(6, 60, 48, 20, 72, 62, "gray"), box(18, 62, 50, 78, 70, 60, "white"), box(17.6, 65, 49.6, 78, 66.4, 50.2, "violet", glow=True),
        box(4, 12, 39.6, 30, 34, 40.1, "vent_white"),
        # open bay between two heavy walls
        box(34, 4, 16, 44, 76, 80, "white"), box(96, 4, 16, 128, 76, 80, "white"), box(44, 4, 68, 96, 76, 80, "white"), box(34, 70, 16, 128, 78, 80, "white"), box(35, 78, 17, 127, 80, 79, "graphite"),
        box(34, 68, 15.6, 128, 69.4, 16.2, "cyan", glow=True), box(44, 4, 16, 96, 16, 68, "gray", up="graphite"), box(44, 66, 22, 96, 67, 25, "lamp_amber", glow=True),
        *pods([106, 120], 24, 16), *console(107, 46, 16), box(34, 40, 15.6, 44, 41, 16.1, "gray"),
        # lens column
        *[drum("y", (70, 0, 44), r, (a, b), t, sides=20) for r, a, b, t in ((15, 58, 70, "graphite"), (12, 50, 58, "bright"), (13, 48.6, 50, "brass"), (10, 38, 48.6, "bright"), (11, 36.6, 38, "brass"), (7, 30, 36.6, "graphite"))],
        *[box(x - 2, 16, 62, x + 2, 66, 66, "steel") for x in (50, 90)],
    ]
    step = curve(8, [(t, x) for k, x in enumerate((-8, 0, 8, 8, 0, -8, -8, -8)) for t in (k + .3 if k else 0, k + 1)][:-1] + [(8, -8)])
    down = curve(8, [(0, -6), (3, -6), (3.3, 6), (7, 6), (7.3, -6), (8, -6)])
    stage = [group([box(52, 16, 26, 88, 18.5, 62, "bright")], slide((0, 0, 1), down)),
             group([box(56, 18.5, 30, 84, 21, 58, "gray"), drum("y", (70, 0, 44), 11, (21, 21.8), "violet", "steel", sides=24)], slide((1, 0, 0), step), slide((0, 0, 1), down))]
    flash = group([drum("y", (70, 0, 44), 3, (22, 30), "light", sides=10, glow=True)], swell((70, 30, 44), curve(1, [(0, 0), (.4, 0), (.45, 1), (.85, 1), (.9, 0), (1, 0)])), when=RUN)
    return rig((8, 5, 5), group(solids), stage, flash, lamp(122, 80, 60))


def etch_cluster():
    """Five plasma chambers around one robot. 8 x 4 x 8."""
    c = (64, 0, 70)
    solids = [
        box(0, 0, 10, 128, 3, 128, "graphite"), drum("y", c, 27, (3, 26), "white", sides=6), drum("y", c, 28, (26, 29), "steel_rivet", hollow=21, sides=6), drum("y", c, 21, (26, 27), "graphite", sides=6),
        *cabinet(22, 3, 14, 106, 25, 36), *pods([36, 52, 68], 14, 14), box(84, 25, 24, 100, 34, 30, "gray"), *console(86.5, 25.5, 24), box(22, 21, 13.6, 106, 22, 14.2, "cyan", glow=True), box(54, 14, 34, 74, 24, 46, "gray"),
        # gas main over the chambers
        box(20, 49, 68, 108, 55, 78, "steel"), box(60, 49, 78, 68, 55, 114, "steel"), box(42, 55, 70, 86, 57, 76, "lamp_amber"),
    ]
    glows = []
    for k, deg in enumerate((-20, 35, 90, 145, 200)):
        x, z = 64 + 44 * math.cos(math.radians(deg)), 72 + 40 * math.sin(math.radians(deg))
        solids += [drum("y", (x, 0, z), 14, (3, 24), "gray", sides=16), drum("y", (x, 0, z), 15, (24, 27), "steel_rivet", sides=16), drum("y", (x, 0, z), 11, (31, 40), "white", sides=16),
                   drum("y", (x, 0, z), 12, (40, 43), "graphite", sides=16), drum("y", (x, 0, z), 2.4, (43, 54), "copper", sides=10), box(x - 5, 43, z - 5, x + 5, 47, z + 5, "graphite"),
                   drum("y", (x, 0, z), 10, (27, 31), "graphite", hollow=8, sides=16)]
        glows.append(group([drum("y", (x, 0, z), 12, (27.4, 30.6), "violet" if k % 2 else "cyan", hollow=10.2, sides=16, glow=True)],
                           swell((x, 29, z), curve(2, [(0, .9), (1, 1.04), (2, .9)], phase=.4 * k)), when=RUN))
    turn = swing("y", c, curve(15, [(0, 0), (1, 60), (3, 60), (4, 120), (6, 120), (7, 180), (9, 180), (10, 240), (12, 240), (13, 300), (14, 300), (15, 360)], ease=True))
    arm = group([drum("y", c, 6, (27, 33), "graphite", "cyan", sides=14), box(62, 31, 70, 66, 33, 88, "bright"), box(60.5, 33, 82, 67.5, 33.8, 92, "gray"), drum("y", (64, 0, 88), 6, (33.8, 34.6), "steel", sides=16)], turn)
    return rig((8, 4, 8), group(solids), glows, arm, lamp(28, 25, 26))


RIGS = {"crystal_puller": crystal_puller, "wire_saw": wire_saw, "wash_bench": wash_bench, "implanter": implanter,
        "tube_furnace": tube_furnace, "exposure_machine": exposure_machine, "etch_cluster": etch_cluster}
BLOCKS = {
    "crystal_puller_t5": "crystal_puller", "wafer_saw_t5": "wire_saw", "wafer_saw_t6": "wire_saw", "wafer_saw_t7": "wire_saw",
    "wafer_cleaner_t5": "wash_bench", "wafer_implanter_t5": "implanter", "film_coater_t5": "tube_furnace",
    "wafer_stepper_t5": "exposure_machine", "wafer_stepper_t6": "exposure_machine", "wafer_stepper_t7": "exposure_machine",
    "wafer_etcher_t5": "etch_cluster", "wafer_etcher_t6": "etch_cluster", "wafer_etcher_t7": "etch_cluster",
}
CELLS = "shape"
