"""Full-size machines of the information age that make parts: the robot assembly line and the
vacuum melting furnace. One block is about a metre."""
import math

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, shown, slide, spin, swell, swing
from pack_rigs_chip import cabinet
from pack_rigs_works import rail

RUN = ["run"]
TAKT = 6.0  # seconds a product stands at each robot
STOPS = (60, 104, 148, 192)
BELT, LANE = 20, 42  # height of the belt and its middle, north to south
BASE, FLOOR, LINK, TOOL = 82, 34, 36, 14  # robot shoulder (z, y), length of both links, length of the tool
TOPS = (33, 30, 42, 45)  # how high the product stands once each robot has added its part


def _reach(out, up):
    """Angles that bring the wrist `out` in front of the shoulder and `up` above it, elbow high:
    upper link, fore link, and the wrist that keeps the tool upright."""
    far = math.hypot(out, up)
    lift, bend = math.degrees(math.atan2(up, out)), math.degrees(math.acos(far / 2 / LINK))
    upper, fore = lift + bend - 90, lift - bend
    return upper, fore - upper, -fore


def _robot(k):
    """Turns to its bin, picks a part, turns back and sets it on the product."""
    x = STOPS[k]
    shoulder, knee, wrist = (x, FLOOR, BASE), (x, FLOOR + LINK, BASE), (x, FLOOR + LINK, BASE - LINK)
    above, work = _reach(40, 28), _reach(40, TOPS[k] + TOOL - FLOOR)
    over, grab = _reach(42, 26), _reach(42, 10)
    poses = [(0, above), (1.2, over), (1.7, grab), (2.1, grab), (2.6, over), (3.7, above), (4.3, work), (4.8, work), (5.4, above), (TAKT, above)]
    turn = lambda n: curve(TAKT, [(t, p[n]) for t, p in poses], ease=True)
    yaw = swing("y", shoulder, curve(TAKT, [(0, 0), (.1, 0), (1.2, 62), (2.6, 62), (3.7, 0), (TAKT, 0)], ease=True))
    upper, fore, hand = swing("x", shoulder, turn(0)), swing("x", knee, turn(1)), swing("x", wrist, turn(2))
    joint = lambda y, z, r, w: drum("x", (0, y, z), r, (x - w, x + w), "graphite", "cyan", sides=16)
    tip = FLOOR + LINK - TOOL
    return [
        group([drum("y", (x, 0, BASE), 10, (1, 4), "graphite", sides=16), drum("y", (x, 0, BASE), 7.4, (4, 21), "white", sides=16)]),
        group([drum("y", (x, 0, BASE), 9, (21, 26), "graphite", sides=16), box(x - 7, 26, BASE - 5, x - 4.2, FLOOR + 5, BASE + 5, "white"),
               box(x + 4.2, 26, BASE - 5, x + 7, FLOOR + 5, BASE + 5, "white"), box(x - 4.2, 26, BASE + 3, x + 4.2, 32, BASE + 12, "gray")], yaw),
        group([box(x - 3.6, FLOOR, BASE - 3.4, x + 3.6, FLOOR + LINK, BASE + 3.4, "white"), box(x - 3.8, FLOOR + 9, BASE - 1, x + 3.8, FLOOR + 26, BASE + 1, "cyan", glow=True),
               joint(FLOOR, BASE, 5.4, 7.6)], upper, yaw),
        group([joint(FLOOR + LINK, BASE, 5, 5.6), box(x - 3, FLOOR + LINK - 3, BASE - 24, x + 3, FLOOR + LINK + 3.4, BASE + 9, "white"),
               drum("z", (x, FLOOR + LINK, 0), 2.6, (BASE - LINK, BASE - 24), "bright", sides=12)], fore, upper, yaw),
        group([joint(FLOOR + LINK, BASE - LINK, 3, 3.6), drum("y", (x, 0, BASE - LINK), 2.2, (tip + 3, FLOOR + LINK - 2), "steel", sides=12),
               box(x - 6, tip + 1.4, BASE - LINK - 2, x + 6, tip + 3.4, BASE - LINK + 2, "graphite"),
               *[box(x + s - .9, tip - 1, BASE - LINK - 1.4, x + s + .9, tip + 1.4, BASE - LINK + 1.4, "lamp_amber") for s in (-5, 5)]], hand, fore, upper, yaw),
        group(_part(k, x, tip - TOPS[k], BASE - LINK - LANE), shown((x, tip, BASE - LINK), TAKT, 2.0, 4.6), hand, fore, upper, yaw, when=RUN),
    ]


def _part(k, x, dy=0, dz=0):
    """What robot `k` adds, in place on a product at `x`, or moved off by (dy, dz)."""
    y, z = BELT + dy, LANE + dz
    if k == 0:  # motor
        return [drum("x", (0, y + 8, z), 5, (x - 8, x + 4), "copper", "graphite", sides=16), drum("x", (0, y + 8, z), 1.4, (x + 4, x + 9), "bright", sides=8)]
    if k == 1:  # control board
        return [box(x - 9, y + 6, z + 6.4, x + 9, y + 7, z + 11.4, "board"), box(x - 7, y + 7, z + 7.2, x - 2, y + 10, z + 10.4, "graphite"),
                box(x + 1, y + 7, z + 7.6, x + 3, y + 9.4, z + 10, "lamp_green", glow=True)]
    if k == 2:  # housing: four walls, open on top
        return [box(x - 11.6, y + 6, z - 11.6, x + 11.6, y + 22, z - 10.4, "white"), box(x - 11.6, y + 6, z + 11.6, x + 11.6, y + 22, z + 12.8, "white"),
                box(x - 12.8, y + 6, z - 11.6, x - 11.6, y + 22, z + 12.8, "white"), box(x + 11.6, y + 6, z - 11.6, x + 12.8, y + 22, z + 12.8, "white"),
                box(x - 8, y + 10, z - 12, x + 8, y + 17, z - 11.5, "vent_white")]
    return [box(x - 13, y + 22, z - 12, x + 13, y + 24, z + 13, "gray"), box(x - 7, y + 24, z - 6, x + 7, y + 25, z + 7, "cyan", glow=True)]


def _products():
    """Out of the west tunnel, past every robot, into the test tunnel; each stop adds a part."""
    out, places = [], (12, *STOPS, 228)
    for k, x in enumerate(places[1:]):
        came = places[k] - x
        ride = slide((1, 0, 0), curve(TAKT, [(0, came), (.2, came), (2.2, 0), (TAKT, 0)], ease=True))
        blank = [box(x - 12, BELT + .2, LANE - 12, x + 12, BELT + 2, LANE + 12.6, "graphite"), box(x - 10, BELT + 2, LANE - 10, x + 10, BELT + 6, LANE + 11.6, "steel_rivet")]
        seen = [shown((x, BELT, LANE), TAKT, 0, 2.2)] if k == len(STOPS) else []
        out.append(group(blank + [s for n in range(min(k, 4)) for s in _part(n, x)], *seen, ride, when=RUN))
        if k < len(STOPS):
            out.append(group(_part(k, x), shown((x, BELT + 8, LANE), TAKT, 4.6, TAKT), when=RUN))
    return out


def assembly_line():
    """Four robots build a machine on a moving belt under a lit gantry. 15 x 6 x 7."""
    solids = [
        box(0, 0, 0, 240, 1, 112, "gray"), box(0, 1, 15, 240, 1.3, 17, "hazard"),
        # belt bed
        box(20, 1, LANE - 13, 220, 6, LANE + 13, "graphite"), box(20, 6, LANE - 14, 220, BELT - 3, LANE - 12, "white"), box(20, 6, LANE + 12, 220, BELT - 3, LANE + 14, "white"),
        box(20, BELT - 3, LANE - 14, 220, BELT, LANE + 14, "graphite", up="belt"), *[box(20, BELT, LANE + s - .8, 220, BELT + 1.6, LANE + s + .8, "bright") for s in (-14.4, 14.4)],
        *[box(x, 8, LANE - 14.4, x + 20, 14, LANE - 13.9, "vent_white") for x in range(32, 212, 44)],
        # control cabinets along the back
        *cabinet(4, 1, 97, 100, 66, 111), *cabinet(140, 1, 97, 236, 66, 111), box(100, 1, 104, 140, 66, 110, "white"),
        *[box(x, 36, 96.6, x + 14, 47, 97.1, "screen", glow=True) for x in (13, 45, 77, 149, 181, 213)],
        *[box(x + 2, 12, 96.6, x + 14, 28, 97.1, "vent_white") for x in (12, 44, 76, 148, 180, 212)],
        box(104, 40, 103.4, 136, 60, 104.1, "screen", glow=True), box(102.6, 38.6, 103.8, 137.4, 61.4, 104.3, "graphite"),
        # cable tray and drops to the robots
        box(4, 70, 98, 236, 72, 108, "gray"), *[drum("x", (0, 73.4, z), 1.3, (6, 234), t, sides=8) for z, t in ((100, "graphite"), (103, "copper"), (106, "graphite"))],
        *[box(x - 1.4, 1, 92, x + 1.4, 3, 98, "graphite") for x in STOPS],
    ]
    # tunnels at both ends, with curtains and a light strip
    for x0, x1, inner in ((0, 24, 24), (216, 240, 216)):
        solids += [box(x0, 1, LANE - 20, x1, 60, LANE - 15, "white"), box(x0, 1, LANE + 15, x1, 60, LANE + 17, "white"), box(x0, 60, LANE - 20, x1, 63, LANE + 17, "graphite"),
                   box(x0, 1, LANE - 15, x0 + 2, 60, LANE + 15, "white") if x0 == 0 else box(x1 - 2, 1, LANE - 15, x1, 60, LANE + 15, "white"),
                   box(x0 + 4, 34, LANE - 20.5, x1 - 4, 48, LANE - 19.9, "screen", glow=True), box(x0, 56, LANE - 20.6, x1, 58, LANE - 19.8, "cyan", glow=True),
                   *[box(inner - .4, 47, LANE - 14.6 + 5 * n, inner + .4, 60, LANE - 10.2 + 5 * n, "graphite") for n in range(6)]]
    # gantry with light bars over the belt
    for x in (28, 118, 208):
        solids += [box(x, 88, 20, x + 4, 94, 110, "white"), box(x, 1, 107, x + 4, 88, 111, "white")]
    solids += [box(x, 1, 20, x + 4, 88, 24, "white") for x in (28, 208)]
    solids += [box(0, 89, z, 240, 94, z + 4, "gray") for z in (20, 62, 106)]
    solids += [box(x, 83, z, x + 76, 85, z + 5, "light", glow=True) for x in (36, 126) for z in (34, 50)]
    solids += [box(x, 85, z + 1.6, x + 1.4, 89, z + 3, "gray") for x in (40, 108, 130, 198) for z in (34, 50)]
    # air duct along the gantry
    solids += [box(34, 82, 63, 206, 94.6, 77, "steel_rivet"), *[box(x, 86, 62.6, x + 20, 91, 63.1, "vent_white") for x in range(44, 200, 34)]]
    # bins the robots pick from, sunk in a rack beside the belt
    for k, x in enumerate(STOPS):
        solids += [box(x - 46, 1, 59, x - 29, 22, 76, "gray"), box(x - 46, 22, 59, x - 29, 29, 60.4, "lamp_amber"), box(x - 46, 22, 74.6, x - 29, 29, 76, "lamp_amber"),
                   box(x - 46, 22, 60.4, x - 44.6, 29, 74.6, "lamp_amber"), box(x - 30.4, 22, 60.4, x - 29, 29, 74.6, "lamp_amber"),
                   box(x - 44, 22, 61, x - 31, 25, 74, ("copper", "board", "white", "gray")[k])]
    # the desk in front and the rail beside it
    desk = [box(112, 1, 3, 128, 15, 13, "white"), box(111, 15, 1.6, 129, 16.4, 13.6, "graphite"), box(113.6, 16.4, 10, 126.4, 27, 11.4, "graphite"),
            box(114.4, 17.2, 9.6, 125.6, 26.2, 10.1, "screen", glow=True), box(114, 16.4, 3.4, 126, 17, 7.4, "gray")]
    cleats = group([box(x, BELT - .1, LANE - 12, x + 1.4, BELT + .15, LANE + 12, "gray") for x in range(26, 206, 11)],
                   slide((1, 0, 0), curve(TAKT, [(0, 0), (.2, 0), (2.2, 11 - 1e-3), (TAKT, 11 - 1e-3)], ease=True)), when=RUN)
    test = group([box(217, 26, LANE - 14.9, 238, 54, LANE - 14.4, "violet", glow=True)], shown((228, 40, LANE), TAKT, 2.4, 4.4), when=RUN)
    return rig((15, 6, 7), group(solids + desk + rail(4, 104, 14, 1) + rail(136, 236, 14, 1)), cleats, _products(), *[_robot(k) for k in range(4)], test, lamp(120, 94, 22))


HEAT = 12.0  # seconds from one pour to the next
AXIS = (72, 62)  # middle of the vessel
TABLE = (80, 0, 66)  # the mould table turns about this line


def _moulds():
    """Four moulds on a table: one is poured, the others cool, then the table moves on by a quarter."""
    cx, _, cz = TABLE
    step = [(0, 0), (9, 0), (11, 90)]
    table = group([drum("y", TABLE, 19, (30, 33), "steel", sides=24), drum("y", TABLE, 3, (33, 37), "graphite", sides=12),
                   *[drum("y", (cx - 12, 0, cz), 5.6, (33, 42), "graphite", "dull", hollow=4, sides=12, turn=("y", 90 * n, TABLE)) for n in range(4)]],
                  swing("y", TABLE, curve(HEAT, step + [(HEAT, 90)], ease=True)), when=RUN)
    out = [table]
    back = swing("y", TABLE, curve(HEAT, step + [(HEAT - 1e-3, 90), (HEAT, 0)], ease=True))
    for n, tex in enumerate(("fire", "hot", "dull", "steel")):
        a = math.radians(90 * n)
        at = (cx - 12 * math.cos(a), 34, cz + 12 * math.sin(a))
        fill = swell(at, curve(HEAT, [(0, 0), (5, 0), (8, 1), (HEAT, 1)])) if n == 0 else swell(at, curve(HEAT, [(0, 1), (HEAT, 1)]))
        out.append(group([drum("y", at, 4, (34, 41), tex, sides=12, glow=n < 2)], fill, back, when=RUN))
    still = group([drum("y", TABLE, 18.8, (30.1, 32.9), "steel", sides=24)])
    return [still, *out]


def _crucible():
    """The coil-wrapped pot tips about its lip; the metal runs down into the mould below."""
    cx, cz, lip = 55, TABLE[2], (67, 72, TABLE[2])
    tip = swing("z", lip, curve(HEAT, [(0, 0), (4.2, 0), (5.4, -52), (7.4, -72), (8.2, -72), (9.6, 0), (HEAT, 0)], ease=True))
    ring = lambda r, a, b, tex, **k: drum("y", (cx, 0, cz), r, (a, b), tex, sides=20, **k)
    pot = group([ring(9.6, 54, 72, "ceramic", hollow=7.4), ring(9.6, 53, 55, "graphite"), *[ring(11.4, y, y + 1.8, "copper", hollow=9.6) for y in (56, 59.4, 62.8, 66.2)],
                 box(cx + 8, 69.6, cz - 2.4, cx + 12, 71, cz + 2.4, "ceramic"), box(cx - 1.6, 58, cz + 11, cx + 1.6, 70, cz + 13, "steel"), box(cx - 1.6, 58, cz - 13, cx + 1.6, 70, cz - 11, "steel")], tip)
    melt = group([ring(7.4, 66, 70, "fire", glow=True)], swell((cx, 58, cz), curve(HEAT, [(0, 1), (5, 1), (8, .02), (10.6, .02), (HEAT, 1)])), tip, when=RUN)
    heat = group([ring(11.7, y, y + 1.6, "hot", hollow=11, glow=True) for y in (57.8, 61.2, 64.6)], swell((cx, 62, cz), curve(HEAT, [(0, 1), (4, 1.02), (4.2, .8), (10.4, .8), (10.6, 1), (HEAT, 1)])), tip, when=RUN)
    stream = group([drum("y", (68, 0, cz), 1.1, (40, 72), "fire", sides=8, glow=True)], shown((68, 72, cz), HEAT, 5.2, 8), when=RUN)
    charge = group([drum("y", (cx, 0, cz), 5, (106, 124), "steel", "bright", sides=12)], slide((0, -1, 0), curve(HEAT, [(0, 0), (9.6, 0), (11.4, 46), (HEAT, 46)], ease=True)),
                   when=RUN)
    return [pot, melt, heat, stream, charge]


def vacuum_furnace():
    """A round vacuum vessel with its front open to view: the pot inside pours into moulds. 9 x 9 x 7."""
    x, y = AXIS
    shell = lambda r, a, b, tex, hollow=0, **k: drum("z", (x, y, 0), r, (a, b), tex, hollow=hollow, sides=28, **k)
    solids = [
        box(0, 0, 0, 144, 1, 112, "gray"),
        shell(44, 38, 100, "white", 40.5), shell(47, 34, 39, "steel", 40), shell(46, 58, 61, "steel_rivet", 43), shell(46, 80, 83, "steel_rivet", 43), shell(47, 97, 101, "steel"),
        shell(40.5, 95, 97, "graphite"), shell(30, 101, 104, "white"),
        *[drum("z", (x + 43.6 * math.cos(a), y + 43.6 * math.sin(a), 0), 1.7, (32.4, 34), "bright", sides=6) for a in [math.tau * (n + .5) / 16 for n in range(16)]],
        # saddles, table post, light inside
        *[box(a, 1, z, b, h, z + 9, "green_rivet") for z in (46, 84) for a, b, h in ((x - 34, x - 18, 26), (x - 18, x + 18, 20), (x + 18, x + 34, 26))], drum("y", TABLE, 5, (21, 30), "steel", sides=12),
        box(58, 97, 86, 86, 98.4, 90, "light", glow=True),
        # charge lock on top
        drum("y", (55, 0, 66), 13, (99, 106), "steel_rivet", sides=20), drum("y", (55, 0, 66), 10, (106, 134), "white", sides=20), drum("y", (55, 0, 66), 12.4, (116, 119), "steel", sides=20),
        drum("y", (55, 0, 66), 12, (134, 138), "graphite", sides=20), drum("x", (0, 112, 66), 3, (64, 74), "graphite", "red", sides=12), box(74, 109, 63, 82, 115, 69, "lamp_amber"),
        *[drum("y", (90, 0, z), 6, (100, 122), "bright", "graphite", sides=16) for z in (54, 76)], *[drum("y", (90, 0, z), 2, (122, 128), "copper", sides=8) for z in (54, 76)],
        # power supply on the left, copper bars into the vessel
        *cabinet(1, 1, 50, 24, 84, 110), *[box(3, y0, 49.6, 22, y0 + 10, 50.1, "vent_white") for y0 in (12, 26)], box(4, 56, 49.4, 21, 68, 50.1, "screen", glow=True),
        *[box(24, y0, z, 32, y0 + 2.4, z + 6, "copper") for y0, z in ((62, 60), (62, 70), (70, 60), (70, 70))],
        # vacuum train on the right
        drum("x", (0, 72, 72), 11, (113, 124), "steel", sides=20), drum("y", (130, 0, 72), 12.6, (58, 88), "white", sides=20), drum("y", (130, 0, 72), 13.8, (55, 58), "steel_rivet", sides=20),
        drum("y", (130, 0, 72), 13.8, (88, 91), "steel_rivet", sides=20), drum("y", (130, 0, 72), 11, (16, 55), "bright", sides=20), *[drum("y", (130, 0, 72), 12.4, (b, b + 1.4), "copper", sides=20) for b in range(20, 54, 6)],
        drum("y", (130, 0, 72), 13, (1, 16), "graphite", sides=20), box(118, 1, 92, 142, 30, 110, "green"), drum("x", (0, 40, 101), 8, (119, 141), "green_rivet", "graphite", sides=16), box(122, 28, 96, 138, 36, 106, "graphite"),
        drum("z", (130, 9, 0), 4, (84, 93), "steel", sides=12), drum("y", (137, 0, 101), 2.6, (46, 104), "steel", sides=10),
        # viewing deck with steps
        box(28, 13.6, 15, 116, 16, 33, "vent"), box(28, 11, 15, 116, 13.6, 17, "gray"), box(28, 11, 31, 116, 13.6, 33, "gray"), *[box(a, 1, b, a + 3, 11, b + 3, "gray") for a in (29, 70, 112) for b in (15, 30)],
        *[box(4 + 8 * n, 4 * n + 2.6, 16, 13 + 8 * n, 4 * n + 5, 32, "vent") for n in range(3)], *rail(28, 60, 15.6, 16), *rail(84, 116, 15.6, 16),
        # desk
        box(64, 1, 1, 80, 14, 12, "white"), box(63, 14, 0, 81, 15.4, 13, "graphite"), box(65, 15.4, 8, 79, 26, 9.6, "graphite"), box(65.8, 16.2, 7.6, 78.2, 25.2, 8.1, "screen", glow=True),
        box(66, 15.4, 1.6, 78, 16, 5.6, "gray"),
    ]
    fan = group([drum("x", (0, 40, 101), 5.6, (117.4, 119), "bright", "coil_across", sides=6)], spin("x", (118, 40, 101), 1), when=RUN)
    return rig((9, 9, 7), group(solids), _crucible(), _moulds(), fan, puffs((137, 105, 101), 26, 5, 5, 2, "puff", (3, 2)), lamp(12, 84, 60))


RIGS = {"assembly_line": assembly_line, "vacuum_furnace": vacuum_furnace}
BLOCKS = {"assembler_t5": "assembly_line", "assembler_t6": "assembly_line", "assembler_t7": "assembly_line", "alloyer_t5": "vacuum_furnace"}
CELLS = "shape"
