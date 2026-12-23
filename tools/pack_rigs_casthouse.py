"""Foundry sections of the information age, each its own machine part: a sand moulding line made of a
moulder, a pouring station, a cooling tunnel and a shake-out, and a melt shop made of tilting furnaces
beside a teeming bay. Sections are open at both ends, so any row of them reads as one line.
One block is about a metre."""
from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, shown, slide, sparks, spin, swell, swing
from pack_rigs_chip import cabinet
from pack_rigs_heavy import desk
from pack_rigs_works import rail

RUN = ["run"]
TAKT = 6.0  # seconds a mould stands in each section
WIDE, STOP, HIDE = 96, 48, 33  # a section, where its mould stands, and how far off it is out of sight in a hood
BED, LANE, DEEP = 18, 58, 112  # height of the roller bed, its middle, and the flat back for cabinets
TOP = BED + 19  # top of a flask


def _hoods():
    """A short hood at each end; moulds change only inside one."""
    out = []
    for x0, x1, edge in ((0, 30, 30), (WIDE - 30, WIDE, WIDE - 30)):
        out += [box(x0, 1, LANE - 20, x1, 44, LANE - 16.6, "green_rivet"), box(x0, 1, LANE + 16.6, x1, 44, LANE + 20, "green_rivet"), box(x0, 44, LANE - 21, x1, 48, LANE + 21, "graphite"),
                box(x0 + 4, 12, LANE - 20.6, x1 - 4, 30, LANE - 19.9, "vent"), box(x0, 40, LANE - 20.6, x1, 41.6, LANE - 19.9, "cyan", glow=True),
                *[box(edge - .4, TOP + 1, LANE - 16 + 5.4 * n, edge + .4, 44, LANE - 11.2 + 5.4 * n, "graphite") for n in range(6)]]
    return out


def _bed():
    """Floor, roller bed and hoods shared by the four line sections."""
    return [box(0, 0, 0, WIDE, 1, DEEP, "gray"), box(0, 1, 13, WIDE, 1.3, 15, "hazard"),
            *[box(0, BED - 6, z, WIDE, BED, z + 3, "green_rivet") for z in (LANE - 16, LANE + 13)], *[drum("z", (4 + 8 * k, BED - 3, 0), 2.4, (LANE - 13, LANE + 13), "bright", sides=10) for k in range(12)],
            *[box(a, 1, z, a + 4, BED - 6, z + 3, "gray") for a in (32, 60) for z in (LANE - 16, LANE + 13)], box(30, BED - 4, LANE - 16.5, 66, BED - 2.6, LANE - 15.9, "cyan", glow=True), *_hoods()]


def _flask(state):
    """A mould box at the stop: "empty", "made" (sand packed, hole open), or the colour of the metal in it."""
    x = STOP
    out = [box(x - 14, BED, LANE - 13, x + 14, BED + 3, LANE + 13, "cast"), *[box(x + s, BED + 3, LANE - 13, x + s + 2.4, TOP, LANE + 13, "red") for s in (-14, 11.6)],
           *[box(x - 11.6, BED + 3, z, x + 11.6, TOP, z + 2.4, "red") for z in (LANE - 13, LANE + 10.6)], *[box(x - 14.6, BED + 10, z, x + 14.6, BED + 12, z + .8, "steel") for z in (LANE - 13.6, LANE + 12.8)]]
    if state != "empty":
        out += [box(x - 11.6, BED + 3, LANE - 10.6, x + 11.6, TOP - 1.6, LANE + 10.6, "light"), _hole("soot" if state == "made" else state)]
    return out


def _hole(tex):
    return drum("y", (STOP, 0, LANE), 3.4, (TOP - 2, TOP - .6), tex, sides=10, glow=tex in ("hot", "dull"))


def _pass(before, after, change):
    """A mould comes out of the west hood, turns from `before` into `after` at `change`, and leaves by the east hood."""
    move = [(0, 0), (.2, 0), (2, 1), (TAKT, 1)]
    ride = lambda a, b: slide((1, 0, 0), curve(TAKT, [(t, a + (b - a) * v) for t, v in move], ease=True))
    at = (STOP, BED + 8, LANE)
    return [group(_flask(before), shown(at, TAKT, 0, change), ride(-HIDE, 0), when=RUN), group(_flask(after), shown(at, TAKT, change, TAKT), when=RUN),
            group(_flask(after), shown(at, TAKT, 0, 2), ride(0, HIDE), when=RUN), group(_flask(before), when=["idle", "fault"])]


def cast_moulder():
    """A squeeze press packs sand from the silo into each flask. 6 x 7 x 7."""
    x = STOP
    still = _bed() + [
        *[box(a, 1, z, a + 6, 74, z + 8, "white") for a in (x - 24, x + 18) for z in (LANE - 30, LANE + 22)], box(x - 24, 74, LANE - 30, x + 24, 88, LANE + 30, "white"), box(x - 25, 88, LANE - 31, x + 25, 91, LANE + 31, "graphite"),
        box(x - 18, 78, LANE - 30.6, x + 18, 86, LANE - 29.9, "screen", glow=True), box(x - 22, 75, LANE - 30.6, x + 22, 76.4, LANE - 29.9, "cyan", glow=True), drum("y", (x, 0, LANE), 7, (62, 74), "brass", sides=16),
        # sand silo behind, its screw to the press
        drum("y", (20, 0, 98), 12, (20, 98), "white", "graphite", sides=20), drum("y", (20, 0, 98), 12.8, (56, 59), "steel", sides=20), drum("y", (20, 0, 98), 12.8, (90, 93), "steel", sides=20), drum("y", (20, 0, 98), 6, (8, 20), "steel", sides=14), *[box(20 + a, 1, 98 + b, 20 + a + 3, 24, 98 + b + 3, "gray") for a in (-11, 8) for b in (-11, 8)],
        drum("y", (20, 0, 98), 2, (98, 108), "bright", sides=8), box(14, 100, 96, x + 3, 109, 105, "bright"), box(x - 3, 91, 84, x + 3, 109, 105, "bright"),
        # hydraulics
        *cabinet(64, 1, 86, 94, 44, 110, "green"), box(67, 26, 85.4, 91, 38, 86.1, "vent"), *[drum("y", (a, 0, 98), 1.6, (44, 80), "copper", sides=8) for a in (70, 75)], box(68, 78, 86, 77, 82, 100, "steel"), *desk(8),
    ]
    down = [(0, 0), (2.1, 0), (2.7, 16), (3.2, 12), (3.7, 17), (4.2, 12), (4.7, 17), (5.4, 0), (TAKT, 0)]
    ram = group([drum("y", (x, 0, LANE), 4, (58, 90), "bright", sides=14), box(x - 14, 60, LANE - 13, x + 14, 66, LANE + 13, "steel_rivet"), box(x - 11, 55, LANE - 10, x + 11, 60, LANE + 10, "brass")], slide((0, -1, 0), curve(TAKT, down, ease=True)))
    return rig((6, 7, 7), group(still), _pass("empty", "made", 2.7), ram, puffs((x, TOP + 2, LANE - 15), 8, 3, 3, 2.4, "puff", (0, -4)), lamp(x + 18, 91, LANE - 24))


def cast_pour():
    """A holding furnace on a tower fills each mould through its bottom nozzle. 6 x 7 x 7."""
    x = STOP
    ring = lambda r, a, b, tex, cap=None, **k: drum("y", (x, 0, LANE), r, (a, b), tex, cap, sides=22, **k)
    still = _bed() + [
        box(x - 18, 1, 90, x + 18, 72, 110, "green_rivet"), box(x - 20, 72, 88, x + 20, 76, 111, "graphite"), *[box(x + s - 3, 58, LANE - 4, x + s + 3, 66, 92, "green_rivet") for s in (-20, 20)], *[box(x + s - 3, 30, 74, x + s + 3, 60, 82, "green_rivet") for s in (-20, 20)],
        ring(17, 52, 80, "white", "ceramic"), ring(17.8, 55, 59, "copper"), ring(17.8, 63, 67, "copper"), ring(17.8, 71, 75, "copper"), ring(18.4, 79, 82, "steel", hollow=12), ring(12, 80, 81, "hot", glow=True), ring(4, 45, 52, "ceramic"), ring(5, 50, 53, "steel"),
        # a hood on posts takes the fumes back to a duct
        *[box(a, 1, 26, a + 5, 92, 31, "white") for a in (2, WIDE - 7)], *[box(a, 92, 26, a + 5, 97, 110, "white") for a in (2, WIDE - 7)], *[box(a, 48, 104, a + 5, 92, 110, "white") for a in (2, WIDE - 7)], box(2, 92, 26, WIDE - 2, 97, 31, "white"), box(2, 93.6, 25.4, WIDE - 2, 95, 26.1, "cyan", glow=True),
        box(x - 22, 97, LANE - 22, x + 22, 102, LANE + 22, "steel_rivet"), box(x - 14, 102, LANE - 14, x + 14, 108, LANE + 14, "steel"), drum("z", (x, 104, 0), 6, (LANE + 10, 110), "bright", sides=14),
        *cabinet(70, 1, 88, 92, 60, 110), box(73, 40, 87.4, 89, 54, 88.1, "screen", glow=True), *[drum("x", (0, 64 + 5 * k, 96), 1.6, (x + 18, 82), "copper", sides=8) for k in range(2)], box(80, 60, 94, 84, 71, 98, "copper"), *desk(8),
    ]
    stream = group([box(x - 1.4, TOP - 1, LANE - 1.4, x + 1.4, 46, LANE + 1.4, "fire", glow=True)], shown((x, 42, LANE), TAKT, 2.4, 4.8), when=RUN)
    rod = group([drum("y", (x, 0, LANE), 1.6, (80, 98), "graphite", sides=8), box(x - 5, 88, LANE - 1.4, x + 5, 91, LANE + 1.4, "brass")], slide((0, 1, 0), curve(TAKT, [(0, 0), (2.1, 0), (2.4, 4), (4.8, 4), (5.1, 0), (TAKT, 0)])))
    return rig((6, 7, 7), group(still), _pass("made", "hot", 2.9), stream, rod, sparks((x, TOP, LANE), TAKT, 2.5, 16, count=8, life=.9, up=9), sparks((x, TOP, LANE), TAKT, 3.7, 14, count=6, life=.8, up=8), lamp(WIDE - 5, 97, 28))


def cast_cooler():
    """A tunnel draws air over the moulds until the metal is solid. 6 x 6 x 7."""
    x = STOP
    fans = (24, 72)
    still = _bed() + [
        *[box(0, 48, z, WIDE, 70, z + 4, "white") for z in (LANE - 24, LANE + 20)], *[box(30, 44, z, 66, 48, z + 4, "white") for z in (LANE - 24, LANE + 20)], box(0, 70, LANE - 25, WIDE, 76, LANE + 25, "white"), box(0, 72, LANE - 25.6, WIDE, 73.4, LANE - 24.9, "cyan", glow=True),
        *[box(4 + 23 * k, 52, LANE - 24.6, 23 + 23 * k, 66, LANE - 23.9, "vent") for k in range(4)], *[drum("y", (a, 0, LANE), 15, (76, 84), "graphite", hollow=13, sides=20) for a in fans], *[box(a - 13, 80.6, LANE - 1, a + 13, 82, LANE + 1, "gray") for a in fans],
        # exhaust main at the back joins the next tunnel
        drum("x", (0, 92, 98), 9, (0, WIDE), "bright", sides=16), *[drum("x", (0, 92, 98), 9.8, (a, a + 2), "steel", sides=16) for a in (0, x - 1, WIDE - 2)], *[drum("y", (a, 0, 98), 6, (40, 84), "bright", sides=14) for a in fans], *[box(a - 8, 40, LANE + 20, a + 8, 56, 106, "gray") for a in fans],
        *[box(a, 1, 90, a + 5, 86, 106, "gray") for a in (2, WIDE - 7)], box(32, 1, 88, 64, 36, 110, "green_rivet"), box(36, 8, 87.4, 60, 28, 88.1, "vent"), *rail(4, 92, 20, 1), 
    ]
    blades = [group([drum("y", (a, 0, LANE), 2.4, (77, 81), "gray", sides=8), *[box(a, 78, LANE - 2, a + 12.4, 79.2, LANE + 2, "bright", turn=("y", 72 * n, (a, 0, LANE))) for n in range(5)]], spin("y", (a, 0, LANE), .8 + .1 * k)) for k, a in enumerate(fans)]
    return rig((6, 6, 7), group(still), _pass("hot", "dull", 3.8), blades, puffs((x, 101, 98), 8, 3, 4, 3, "puff", (4, 0)), lamp(WIDE - 6, 76, LANE - 18))


def _casting(x, h, z, tex):
    """A spoked hub."""
    return [drum("y", (x, 0, z), 8.4, (h, h + 6), tex, sides=16), drum("y", (x, 0, z), 4, (h + 6, h + 11), tex, hollow=2, sides=12), *[box(x - 1, h, z + 6, x + 1, h + 4, z + 10, tex, turn=("y", 60 * n, (x, 0, z))) for n in range(6)]]


def cast_shaker():
    """The flask is shaken empty and a gantry lifts the casting onto the belt in front. 6 x 6 x 7."""
    x, belt = STOP, 27
    still = _bed() + [
        *[box(a, 1, z, a + 6, 92, z + 6, "white") for a in (0, WIDE - 6) for z in (16, 100)], *[box(a, 92, 14, a + 6, 100, 108, "white") for a in (0, WIDE - 6)], box(6, 94, 102, WIDE - 6, 100, 107, "white"), box(6, 94, 15, WIDE - 6, 100, 19, "white"), box(0, 96, 13.4, WIDE, 97.4, 14.1, "cyan", glow=True),
        # casting belt with a cooling box over its east end
        box(30, 1, belt - 9, 95, 12, belt + 9, "green_rivet"), box(30, 12, belt - 10, 95, 14, belt + 10, "graphite", up="belt"), *[box(30, 14, belt + s, 95, 15.4, belt + s + 1, "bright") for s in (-10, 9)],
        *[box(70, 14, belt + s, 95, 34, belt + s + 1.6, "white") for s in (-11, 9.4)], box(69, 34, belt - 12, 96, 37, belt + 12, "graphite"), box(73, 20, belt - 11.6, 92, 30, belt - 10.9, "vent"),
        # sand goes down the grate and back by the bucket tower
        box(x - 16, 4, LANE - 12, x + 16, 11, LANE + 12, "steel"), box(8, 1, 84, 32, 84, 106, "green_rivet"), box(6, 84, 82, 34, 90, 108, "graphite"), box(12, 58, 83.4, 28, 74, 84.1, "vent"), box(18, 4, LANE + 10, 24, 14, 86, "steel"), *cabinet(62, 1, 86, 90, 58, 108), box(66, 38, 85.4, 86, 52, 86.1, "screen", glow=True), *desk(8),
    ]
    grab, set_down = 2.6, 4.2
    z = slide((0, 0, -1), curve(TAKT, [(0, 0), (3.1, 0), (3.9, LANE - belt), (4.5, LANE - belt), (5.6, 0), (TAKT, 0)], ease=True))
    y = slide((0, -1, 0), curve(TAKT, [(0, 0), (1.9, 0), (2.5, 32), (2.7, 32), (3.2, 0), (3.7, 0), (4.1, 36), (4.3, 36), (4.7, 0), (TAKT, 0)], ease=True))
    bridge = group([box(6, 100, LANE - 5, WIDE - 6, 106, LANE + 5, "red"), box(x - 8, 88, LANE - 7, x + 8, 104, LANE + 7, "green_rivet")], z)
    mast = group([box(x - 3, 72, LANE - 3, x + 3, 110, LANE + 3, "bright"), box(x - 12, 68, LANE - 4, x + 12, 72, LANE + 4, "graphite"), *[box(x + s - 1.2, 56, LANE - 3, x + s + 1.2, 68, LANE + 3, "brass") for s in (-10, 10)]], y, z)
    held = group(_casting(x, 54, LANE, "dull"), shown((x, 58, LANE), TAKT, grab, set_down), y, z, when=RUN)
    off = curve(TAKT, [(0, 34), (set_down, 0), (set_down + .3, 0), (TAKT, 34)])
    laid = group(_casting(x, 15.6, belt, "dull"), shown((x, 18, belt), TAKT, set_down, TAKT), slide((1, 0, 0), off), when=RUN)
    grit = [group([box(x - 10 + 5 * k, 12, LANE - 6 + 4 * (k % 3), x - 7 + 5 * k, 15, LANE - 3 + 4 * (k % 3), "light")], shown((x - 8 + 5 * k, 13, LANE), TAKT, 2 + .1 * k, 3.6 + .1 * k), slide((0, -1, 0), curve(TAKT, [(0, 0), (2, 0), (3.6, 9), (TAKT, 9)])), when=RUN) for k in range(5)]
    return rig((6, 6, 7), group(still), _pass("dull", "empty", 2.6), bridge, mast, held, laid, grit, puffs((x, TOP + 2, LANE), 14, 4, 3, 3.4, "puff", (3, 0)), lamp(WIDE - 3, 100, 20))


HEAT = 12.0  # seconds from one pour to the next
BAY, MID, SHOP = 80, 40, 128  # a melt-shop section, its middle, its depth
FLOOR = 44  # the melting platform
GUTTER, LIP = 38, 34  # middle and floor height of the launder every section shares


def _launder(gap=None):
    """A brick-lined trough along the front that carries metal from section to section."""
    z = GUTTER
    return [box(0, LIP - 4, z - 9, BAY, LIP, z + 9, "cast_rivet"), *[box(0, LIP, z + s, BAY, LIP + 7, z + s + 3, "brick") for s in (-9, 6)], box(0, LIP + 1, z - 9.6, BAY, LIP + 3, z - 8.9, "steel"), *[box(a, 1, z - 6, a + 5, LIP - 4, z + 6, "gray") for a in (2, BAY - 7)]]


def _metal():
    """Metal running in the launder: a bright sheet with darker skin drifting along it."""
    sheet = group([box(0, LIP, GUTTER - 6, BAY, LIP + 2.4, GUTTER + 6, "hot", glow=True)], when=RUN)
    skin = group([box(20 * k + 2, LIP + 2.4, GUTTER - 4 + 3 * (k % 2), 20 * k + 10, LIP + 2.8, GUTTER - 1 + 3 * (k % 2), "dull", glow=True) for k in range(3)], slide((1, 0, 0), curve(2, [(0, 0), (2, 20)])), when=RUN)
    return [sheet, skin]


def _shop(roof=134):
    """Floor, crane posts and the runway shared by the melt-shop sections."""
    return [box(0, 0, 0, BAY, 1, SHOP, "gray"), box(0, 1, 13, BAY, 1.3, 15, "hazard"), *[box(a, 1, b, a + 4, 126, b + 8, "white") for a in (0, BAY - 4) for b in (20, 116)], *[box(a, 122, 18, a + 4, 130, 126, "white") for a in (0, BAY - 4)],
            box(0, 130, 20, BAY, roof, 28, "red"), box(0, 130, 116, BAY, roof, 124, "red"), box(0, 131, 19.4, BAY, 132.4, 20.1, "cyan", glow=True)]


def tilting_furnace():
    """A coreless pot on a platform tips over its front lip into the launder. 5 x 9 x 8."""
    x, body, pivot = MID, (MID, 0, 80), (0, 80, 58)
    lean = curve(HEAT, [(0, 0), (1, 0), (2.4, -34), (5.4, -36), (7, 0), (HEAT, 0)], ease=True)
    tip = swing("x", pivot, lean)
    still = _shop() + _launder() + [
        box(0, FLOOR - 4, 50, BAY, FLOOR, 126, "vent"), box(0, FLOOR - 8, 50, BAY, FLOOR - 4, 53, "hazard"), *[box(a, 1, b, a + 6, FLOOR - 4, b + 6, "gray") for a in (1, BAY - 7) for b in (52, 118)], box(8, 1, 66, BAY - 8, FLOOR - 6, 112, "green_rivet"), *[box(20 + 6 * k, 10, 65.4, 24 + 6 * k, 30, 66.1, "vent") for k in range(7)],
        *[box(x + s - 3, FLOOR, 50, x + s + 3, 80, 66, "green_rivet") for s in (-31, 31)], *[box(x + s - 4, 76, 51, x + s + 4, 85, 65, "green") for s in (-31, 31)], *cabinet(4, FLOOR, 108, BAY - 4, 92, 126), box(10, 70, 107.4, 28, 84, 108.1, "screen", glow=True), box(38, FLOOR + 10, 107.4, 70, FLOOR + 22, 108.1, "vent"), box(6, 63, 107.4, BAY - 6, 64.4, 108.1, "cyan", glow=True),
        *[drum("z", (a, h, 0), 2, (98, 109), "copper", sides=10) for a in (x - 8, x + 8) for h in (58, 66)], drum("x", (0, 112, 104), 7, (0, BAY), "bright", sides=16), drum("y", (x, 0, 104), 5, (98, 112), "bright", sides=14), box(x - 20, 96, 84, x + 20, 100, 112, "steel_rivet"), drum("y", (x, 0, 104), 6, (112, 142), "bright", "soot", sides=16), *desk(8),
    ]
    ring = lambda r, a, b, tex, **k: drum("y", body, r, (a, b), tex, sides=24, **k)
    pot = group([ring(22, 50, 54, "cast_rivet"), ring(20, 54, 88, "graphite"), *[ring(22, 55 + 5 * k, 58.4 + 5 * k, "copper") for k in range(6)], ring(23, 86, 90, "cast_rivet", hollow=15), ring(15.4, 86, 88.6, "hot", glow=True),
                 *[box(x + s - 2, 50, 56, x + s + 2, 88, 94, "green_rivet") for s in (-25, 25)], box(x - 5, 86, 48, x + 5, 88, 66, "ceramic"), *[box(x + s, 88, 48, x + s + 1.6, 91, 64, "ceramic") for s in (-5, 3.4)], drum("x", pivot, 3, (x - 33, x + 33), "bright", sides=12)], tip)
    rams = group([drum("y", (x + s, 0, 88), 2, (46, 64), "bright", sides=10) for s in (-27, 27)], slide((0, 1, 0), curve(HEAT, [(t, -v * 14 / 34) for t, v in lean["keys"]], ease=True)))
    pour = group([box(x - 2, LIP + 2, GUTTER - 1.6, x + 2, 79, GUTTER + 1.8, "fire", glow=True), box(x - 2.4, 76, GUTTER, x + 2.4, 79, 54, "hot", glow=True)], shown((x, 60, GUTTER), HEAT, 2.2, 5.6), when=RUN)
    return rig((5, 9, 8), group(still), pot, rams, pour, _metal(), sparks((x, LIP + 4, GUTTER), HEAT, 2.4, 24, count=9, life=1.0, up=14), sparks((x, LIP + 4, GUTTER), HEAT, 4, 20, count=7, life=.9, up=12), puffs((x, 142, 104), 14, 4, 4, 4, "smoke", (4, 2)), lamp(8, 92, 118))


def melt_teemer():
    """The launder drops metal into moulds on a turntable; tongs lift each set ingot onto the rack behind. 5 x 8 x 8."""
    x, hub = MID, (MID, 0, 58)
    out, reach = 20, 100  # moulds sit this far from the hub; the rack's middle, front to back
    still = _shop() + _launder() + [
        box(x - 13, LIP - 7, GUTTER - 11, x + 13, LIP + 9, GUTTER - 6, "brick"), box(x - 13, LIP + 6, GUTTER + 6, x + 13, LIP + 9, GUTTER + 10, "brick"), drum("y", (x, 0, GUTTER), 3, (26, LIP - 4), "ceramic", sides=10), box(x - 6, LIP - 7, GUTTER - 6, x + 6, LIP - 4, GUTTER + 6, "steel"),
        drum("y", hub, 10, (1, 5), "graphite", sides=20), *[box(a, 1, b, a + 5, 12, b + 24, "gray") for a in (12, BAY - 17) for b in (88,)], *[drum("x", (0, 13, 90 + 5 * k), 2, (10, BAY - 10), "bright", sides=10) for k in range(5)],
        *[box(a, 15, 90, a + 9, 34, 100, "steel") for a in (12, BAY - 21)], box(4, 1, 20, 14, 30, 32, "white"), box(4.8, 16, 19.4, 13.2, 27, 20.1, "screen", glow=True), box(0, 100, 122, BAY, 104, 126, "white"), *rail(54, BAY - 4, 20, 1),
    ]
    step = [(0, 0), (8.6, 0), (10.6, 90)]
    table = group([drum("y", hub, 29, (5, 8), "steel_rivet", sides=28), *[s for n in range(4) for s in _mould(x, hub, out, 90 * n)]], swing("y", hub, curve(HEAT, step + [(HEAT, 90)], ease=True)), when=RUN)
    idle = group([drum("y", hub, 29, (5, 8), "steel_rivet", sides=28), *[s for n in range(4) for s in _mould(x, hub, out, 90 * n)]], when=["idle", "fault"])
    back = swing("y", hub, curve(HEAT, step + [(HEAT - 1e-3, 90), (HEAT, 0)], ease=True))
    ingot = lambda tex, z, glow, y=9: [box(x - 4, y, z - 4, x + 4, y + 15, z + 4, tex, glow=glow)]
    front, side, rear = hub[2] - out, hub[2], hub[2] + out
    fill = group(ingot("fire", front, True), swell((x, 9, front), curve(HEAT, [(0, 0), (1, 0), (1.1, .1), (7.6, 1), (HEAT, 1)])), back, when=RUN)
    set_ = group([box(x - out - 4, 9, side - 4, x - out + 4, 24, side + 4, "hot", glow=True)], back, when=RUN)
    pick, drop = 3, 6.4
    done = group(ingot("dull", rear, True), shown((x, 16, rear), HEAT, 0, pick), when=RUN)
    y = slide((0, -1, 0), curve(HEAT, [(0, 0), (1.2, 0), (2.8, 50), (3.1, 50), (4.4, 8), (5.2, 8), (6.2, 44), (6.6, 44), (7.8, 0), (HEAT, 0)], ease=True))
    z = slide((0, 0, 1), curve(HEAT, [(0, 0), (3.8, 0), (5.4, reach - rear), (7, reach - rear), (9, 0), (HEAT, 0)], ease=True))
    crab = group([box(4, 124, rear - 7, BAY - 4, 130, rear + 7, "red"), box(x - 10, 130, rear - 9, x + 10, 140, rear + 9, "green_rivet")], z)
    tongs = group([box(x - .6, 92, rear - .6, x + .6, 124, rear + .6, "graphite"), box(x - 8, 86, rear - 3, x + 8, 92, rear + 3, "graphite"), *[box(x + s - 1, 68, rear - 2, x + s + 1, 86, rear + 2, "brass") for s in (-5.4, 5.4)]], y, z)
    held = group(ingot("dull", rear, True, 59), shown((x, 66, rear), HEAT, pick, drop), y, z, when=RUN)
    laid = group(ingot("dull", reach, True, 15), shown((x, 22, reach), HEAT, drop, HEAT), when=RUN)
    stream = group([box(x - 1.3, 12, GUTTER - 1.3, x + 1.3, 27, GUTTER + 1.3, "fire", glow=True)], shown((x, 20, GUTTER), HEAT, 1, 7.4), when=RUN)
    return rig((5, 8, 8), group(still), table, idle, fill, set_, done, crab, tongs, held, laid, stream, _metal(), sparks((x, 24, GUTTER), HEAT, 1.4, 16, count=7, life=.9, up=10), sparks((x, 25, GUTTER), HEAT, 5, 14, count=6, life=.8, up=9), puffs((x, 40, reach), 12, 3, 5, 2.6, "puff", (3, 0)), lamp(9, 30, 26))


def _mould(x, hub, out, deg):
    """An open iron mould on the turntable; its front face is slotted so the metal shows."""
    z, at = hub[2] - out, ("y", deg, hub)
    return [box(x - 7, 8, z + 4, x + 7, 25, z + 7, "graphite", turn=at), *[box(x + s, 8, z - 7, x + s + 3, 25, z + 4, "graphite", turn=at) for s in (-7, 4)], *[box(x + s, 8, z - 7, x + s + 2, 25, z - 4.2, "graphite", turn=at) for s in (-4, 2)], box(x - 7.6, 12, z - 7.6, x + 7.6, 14, z - 6.9, "steel", turn=at)]


RIGS = {"cast_moulder": cast_moulder, "cast_pour": cast_pour, "cast_cooler": cast_cooler, "cast_shaker": cast_shaker, "tilting_furnace": tilting_furnace, "melt_teemer": melt_teemer}
BLOCKS = {"caster_t5": "cast_pour", "melter_t5": "tilting_furnace", **{k: k for k in ("cast_moulder", "cast_cooler", "cast_shaker", "melt_teemer")}}
CELLS = "shape"
