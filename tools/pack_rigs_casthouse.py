"""Full-size foundry halls of the information age: the melt shop and the moulding line.
One block is about a metre."""
from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, shown, slide, sparks, spin, swell, swing
from pack_rigs_chip import cabinet
from pack_rigs_heavy import desk
from pack_rigs_works import rail

RUN = ["run"]
TURN = 20.0  # seconds for one ladle round: fill at the west pot, empty, fill at the east pot, empty
WEST, EAST, MID, LADLE = 36, 124, 80, 38
FLOOR = 44  # the melting platform
TAKT = 5.0  # seconds between moulds
STEP, BED, LANE = 36, 18, 58


def _pot(x, at):
    """A coreless pot in its cradle; it tips over its front lip while the ladle waits, `at` seconds in."""
    pivot, body = (0, 80, 60), (x, 0, 82)
    lean = curve(TURN, [(0, 0), (at, 0), (at + 1.2, -34), (at + 3, -34), (at + 4.4, 0), (TURN, 0)] if at else [(0, -16), (.8, -34), (3, -34), (4.4, 0), (19, 0), (TURN, -16)], ease=True)
    tip = swing("x", pivot, lean)
    shell = [
        drum("y", body, 21, (50, 54), "cast_rivet", sides=24), drum("y", body, 19, (54, 88), "graphite", sides=24), *[drum("y", body, 21, (55 + 5 * k, 58.4 + 5 * k), "copper", sides=24) for k in range(6)], drum("y", body, 22, (86, 90), "cast_rivet", hollow=14, sides=24), drum("y", body, 14.4, (86, 88.6), "hot", sides=24, glow=True),
        *[box(x + s - 2, 50, 58, x + s + 2, 88, 96, "green_rivet") for s in (-24, 24)], box(x - 5, 86, 50, x + 5, 88, 68, "ceramic"), *[box(x + s, 88, 50, x + s + 1.6, 91, 66, "ceramic") for s in (-5, 3.4)], drum("x", pivot, 3, (x - 32, x + 32), "bright", sides=12),
    ]
    cradle = [*[box(x + s - 3, FLOOR, 52, x + s + 3, 80, 68, "green_rivet") for s in (-30, 30)], *[box(x + s - 4, 76, 53, x + s + 4, 85, 67, "green") for s in (-30, 30)]]
    rams = group([drum("y", (x + s, 0, 90), 2, (46, 64), "bright", sides=10) for s in (-26, 26)], slide((0, 1, 0), curve(TURN, [(t, -v * 14 / 34) for t, v in lean["keys"]], ease=True)))
    start = at + 1 if at else .6
    pour = group([box(x - 1.8, 44, LADLE - 1.4, x + 1.8, 80, LADLE + 1.8, "fire", glow=True), box(x - 2.4, 78, LADLE, x + 2.4, 81, 56, "hot", glow=True)], shown((x, 60, LADLE), TURN, start, start + 2.4), when=RUN)
    return [group(cradle), group(shell, tip), rams, pour, *sparks((x, 46, LADLE), TURN, start + .4, 26, count=10, life=1.0, up=16)]


def melt_shop():
    """Two tilting pots on a platform fill a ladle that a crane carries to the pouring box. 10 x 9 x 8."""
    still = [
        box(0, 0, 0, 160, 1, 128, "gray"), box(0, 1, 15, 160, 1.3, 17, "hazard"),
        # platform with legs, pits closed by green panels
        box(0, FLOOR - 4, 52, 160, FLOOR, 126, "vent"), box(0, FLOOR - 8, 52, 160, FLOOR - 4, 55, "hazard"), *[box(a, 1, b, a + 6, FLOOR - 4, b + 6, "gray") for a in (1, 77, 153) for b in (54, 118)], box(8, 1, 66, 72, FLOOR - 6, 112, "green_rivet"), box(88, 1, 66, 152, FLOOR - 6, 112, "green_rivet"), *[box(a + 6 * k, 10, 65.4, a + 4 + 6 * k, 30, 66.1, "vent") for a in (20, 100) for k in range(7)],
        *rail(66, 94, 54, FLOOR), *cabinet(4, FLOOR, 108, 72, 94, 126), *cabinet(88, FLOOR, 108, 156, 94, 126), *[box(a, 70, 107.4, a + 14, 84, 108.1, "screen", glow=True) for a in (14, 98)], *[box(a, FLOOR + 10, 107.4, a + 20, FLOOR + 22, 108.1, "vent") for a in (42, 126)], *[box(a, 63, 107.4, a + 64, 64.4, 108.1, "cyan", glow=True) for a in (6, 90)],
        *[drum("z", (a, h, 0), 2, (98, 109), "copper", sides=10) for a in (28, 44, 116, 132) for h in (58, 66)],
        # crane runway
        *[box(a, 1, b, a + 6, 126, b + 8, "white") for a in (0, 154) for b in (34, 104)], *[box(a, 122, 30, a + 6, 130, 116, "white") for a in (0, 154)], box(0, 126, 34, 160, 134, 40, "red"), box(0, 126, 44, 160, 134, 50, "red"), box(0, 132, 33, 160, 134, 34, "bright"), box(6, 122, 106, 154, 130, 111, "white"), box(4, 129, 33.4, 156, 130.4, 34.1, "cyan", glow=True),
        # fume main
        drum("x", (0, 114, 98), 6, (8, 152), "bright", sides=16), drum("y", (MID, 0, 98), 7, (114, 142), "bright", "soot", sides=16), *[drum("y", (a, 0, 98), 4, (96, 114), "bright", sides=12) for a in (WEST, EAST)],
        # pouring box and the pig bed under it
        *[box(MID + s, 1, 24, MID + s + 4, 24, 50, "cast_rivet") for s in (-15, 11)], box(MID - 15, 18, 26, MID + 15, 22, 48, "brick"), *[box(MID - 15, 22, b, MID + 15, 28, b + 3, "brick") for b in (26, 45)], *[box(MID + s, 22, 26, MID + s + 3, 28, 48, "brick") for s in (-15, 12)], box(MID - 12, 22, 29, MID + 12, 26, 45, "hot", glow=True), box(MID - 9, 1, 26, MID + 9, 5, 48, "cast"),
        *desk(80), box(130, 1, 20, 156, 14, 34, "timber"), *[box(132 + 6 * k, 12, 21.4, 137 + 6 * k, 17 + k % 2 * 2, 32.6, "ingot") for k in range(4)],
    ]
    # the ladle's round
    x = curve(TURN, [(0, WEST - MID), (3.4, WEST - MID), (5.2, 0), (8.2, 0), (10, EAST - MID), (13.4, EAST - MID), (15.2, 0), (18.2, 0), (TURN, WEST - MID)], ease=True)
    go = slide((1, 0, 0), x)
    ladle = group([
        drum("y", (MID, 0, LADLE), 11, (38, 58), "cast_rivet", hollow=9, sides=20), drum("y", (MID, 0, LADLE), 9.6, (38, 41), "cast", sides=20), drum("y", (MID, 0, LADLE), 12, (55, 58), "steel", hollow=9, sides=20), drum("y", (MID, 0, LADLE), 11.8, (44, 47), "red", hollow=10, sides=20), drum("y", (MID, 0, LADLE), 2.4, (35, 38), "brass", sides=10),
        *[box(MID + s - 1, 48, LADLE - 1.4, MID + s + 1, 78, LADLE + 1.4, "steel") for s in (-13, 13)], box(MID - 15, 76, LADLE - 2.6, MID + 15, 81, LADLE + 2.6, "red"),
    ], go)
    trolley = group([box(MID - 12, 134, 32, MID + 12, 142, 52, "green_rivet"), drum("x", (0, 138, 42), 4, (MID - 8, MID + 8), "steel", sides=12), *[box(MID + s - .5, 81, LADLE - .5, MID + s + .5, 134, LADLE + .5, "graphite") for s in (-7, 7)]], go)
    fills = []
    for a, b in ((2.2, 6.6), (12.2, 16.6)):
        fills.append(group([drum("y", (MID, 0, LADLE), 9, (50, 53), "hot", sides=20, glow=True)], shown((MID, 52, LADLE), TURN, a, b), go, when=RUN))
    teem = [group([box(MID - 1.4, 26, LADLE - 1.4, MID + 1.4, 36, LADLE + 1.4, "fire", glow=True)], shown((MID, 31, LADLE), TURN, a, a + 2.4), when=RUN) for a in (5.5, 15.5)]
    pigs = [group([box(MID - 6, 5, 28 + 5 * k, MID + 6, 9, 31.6 + 5 * k, "hot", glow=True)], swell((MID, 5, 30 + 5 * k), curve(TURN / 2, [(0, .9), (4.8, .05), (5.4 + .5 * k, .05), (6 + .5 * k, 1), (TURN / 2, .9)])), when=RUN) for k in range(4)]
    return rig((10, 9, 8), group(still), _pot(WEST, 0), _pot(EAST, 10), ladle, trolley, fills, teem, pigs, sparks((MID, 27, LADLE), TURN / 2, 6, 16, count=6, life=.8, up=8), puffs((MID, 142, 98), 14, 5, 4, 4, "smoke", (4, 2)), lamp(8, 94, 118))


def _ride(k):
    """One step east, then a wait."""
    return slide((1, 0, 0), curve(TAKT, [(0, 0), (3.4, 0), (4.8, STEP), (TAKT, STEP)], ease=True))


def moulding_line():
    """Sand moulds are filled, cooled in a tunnel and broken open; a gantry lifts the castings out. 18 x 7 x 7."""
    stops = [22 + STEP * k for k in range(8)]
    pour_x, open_x = stops[1], stops[6]
    still = [
        box(0, 0, 0, 288, 1, 112, "gray"), box(0, 1, 13, 288, 1.3, 15, "hazard"),
        # roller bed
        *[box(4, BED - 6, z, 284, BED, z + 3, "green_rivet") for z in (LANE - 16, LANE + 13)], *[drum("z", (8 + 8 * k, BED - 3, 0), 2.4, (LANE - 13, LANE + 13), "bright", sides=10) for k in range(35)], *[box(a, 1, z, a + 4, BED - 6, z + 3, "gray") for a in range(6, 284, 45) for z in (LANE - 16, LANE + 13)], box(4, BED - 4, LANE - 16.5, 284, BED - 2.6, LANE - 15.9, "cyan", glow=True),
        # moulding press on the west end
        *[box(a, 1, z, a + 6, 78, z + 8, "white") for a in (4, 34) for z in (LANE - 26, LANE + 18)], box(4, 78, LANE - 26, 40, 96, LANE + 26, "white"), box(3, 96, LANE - 27, 41, 99, LANE + 27, "graphite"), box(8, 84, LANE - 26.6, 36, 92, LANE - 25.9, "screen", glow=True), box(6, 80, LANE - 26.6, 38, 81.4, LANE - 25.9, "cyan", glow=True), drum("y", (22, 0, LANE), 7, (66, 78), "brass", sides=16), drum("y", (22, 0, 100), 9, (1, 88), "white", "gray", sides=18), box(18, 82, 84, 26, 88, 100, "steel"),
        # pouring station: tower, holding furnace
        box(pour_x - 14, 1, 90, pour_x + 14, 72, 110, "green_rivet"), box(pour_x - 16, 72, 88, pour_x + 16, 76, 111, "green"), *[box(pour_x + s - 2, 60, 62, pour_x + s + 2, 66, 92, "green_rivet") for s in (-14, 14)], drum("y", (pour_x, 0, LANE + 6), 15, (52, 74), "white", "ceramic", sides=22), drum("y", (pour_x, 0, LANE + 6), 15.6, (56, 59), "copper", sides=22), drum("y", (pour_x, 0, LANE + 6), 15.6, (64, 67), "copper", sides=22), drum("y", (pour_x, 0, LANE + 6), 10, (74, 75), "hot", sides=20, glow=True), drum("y", (pour_x, 0, LANE), 3, (46, 52), "ceramic", sides=10),
        # cooling tunnel over three stops
        *[box(stops[2] - 16, BED, z, stops[4] + 16, 56, z + 4, "white") for z in (LANE + 18,)], box(stops[2] - 16, 34, LANE - 22, stops[4] + 16, 56, LANE - 18, "white"), box(stops[2] - 17, 56, LANE - 23, stops[4] + 17, 62, LANE + 23, "white"), box(stops[2] - 16, 58, LANE - 23.6, stops[4] + 16, 59.4, LANE - 22.9, "cyan", glow=True), *[box(stops[2] - 10 + 26 * k, 38, LANE - 22.6, stops[2] + 8 + 26 * k, 52, LANE - 21.9, "vent") for k in range(4)], *[box(a, 1, z, a + 4, 34 if z < LANE else BED, z + 4, "gray") for a in (stops[2] - 16, stops[4] + 12) for z in (LANE - 22, LANE + 18)], *[drum("y", (stops[k], 0, LANE), 11, (62, 66), "graphite", hollow=9.4, sides=20) for k in (2, 3, 4)], drum("x", (0, 78, LANE + 30), 6, (stops[2], stops[4] + 14), "bright", sides=14), *[drum("y", (stops[k], 0, LANE + 30), 4, (62, 78), "bright", sides=12) for k in (2, 4)], *[box(stops[k] - 5, 56, LANE + 22, stops[k] + 5, 62, LANE + 35, "gray") for k in (2, 4)], box(stops[3] - 22, 1, 84, stops[3] + 22, 58, 106, "gray"), box(stops[3] - 18, 10, 83.4, stops[3] + 18, 46, 84.1, "vent"), drum("y", (stops[3], 0, LANE + 30), 4, (58, 78), "bright", sides=12),
        # knock-out: sand hopper and the gantry
        *[box(a, 1, z, a + 6, 92, z + 6, "white") for a in (open_x - 24, open_x + 24) for z in (18, 90)], *[box(a, 92, 16, a + 6, 100, 98, "white") for a in (open_x - 24, open_x + 24)], box(open_x - 24, 94, 90, open_x + 30, 100, 96, "white"), box(open_x - 24, 95, 15.4, open_x + 30, 97, 16.1, "cyan", glow=True), box(open_x - 24, 93, 16, open_x + 30, 100, 20, "white"),
        # castings leave on a belt in front
        box(open_x - 20, 1, 22, 284, 12, 38, "green_rivet"), box(open_x - 20, 12, 21, 284, 14, 39, "graphite", up="belt"), *[box(open_x - 20, 14, z, 284, 15.4, z + 1, "bright") for z in (21, 38)],
        *cabinet(stops[4] + 22, 1, 92, stops[4] + 50, 66, 110), box(stops[4] + 27, 42, 91.4, stops[4] + 45, 56, 92.1, "screen", glow=True), *desk(144), *rail(100, 196, 20, 1), box(278, 1, 104, 288, 24, 112, "graphite"),
    ]
    flask = lambda x: [box(x - 14, BED, LANE - 13, x + 14, BED + 3, LANE + 13, "cast"), *[box(x + s, BED + 3, LANE - 13, x + s + 2.4, BED + 19, LANE + 13, "green_rivet") for s in (-14, 11.6)], *[box(x - 11.6, BED + 3, z, x + 11.6, BED + 19, z + 2.4, "green_rivet") for z in (LANE - 13, LANE + 10.6)]]
    sand = lambda x: [box(x - 11.6, BED + 3, LANE - 10.6, x + 11.6, BED + 17.4, LANE + 10.6, "light")]
    moulds = []
    for k, x in enumerate(stops[:7]):
        ride = _ride(k)
        hole = [("soot", False), ("hot", True), ("hot", True), ("dull", True), ("dull", True), ("steel", False), None][k]
        moulds.append(group(flask(x) + (sand(x) if k < 6 else []), ride))
        if hole and k != 1:
            moulds.append(group([drum("y", (x, 0, LANE), 3.4, (BED + 17, BED + 18.4), hole[0], sides=10, glow=hole[1])], ride, when=RUN))
    moulds.append(group([drum("y", (pour_x, 0, LANE), 3.4, (BED + 17, BED + 18.4), "hot", sides=10, glow=True)], shown((pour_x, BED + 17, LANE), TAKT, 1.2, TAKT), _ride(1), when=RUN))
    pour = group([box(pour_x - 1.3, BED + 18, LANE - 1.3, pour_x + 1.3, 47, LANE + 1.3, "fire", glow=True)], shown((pour_x, 40, LANE), TAKT, .4, 2.8), when=RUN)
    press = group([drum("y", (22, 0, LANE), 4, (52, 74), "bright", sides=14), box(9, 44, LANE - 12, 35, 53, LANE + 12, "steel_rivet"), box(11.6, 41, LANE - 10, 32.4, 44, LANE + 10, "brass")], slide((0, -1, 0), curve(TAKT, [(0, 0), (.6, 0), (1.2, 5), (1.8, 2), (2.2, 5), (3, 0), (TAKT, 0)], ease=True)))
    fans = [group([drum("y", (stops[k], 0, LANE), 2, (62, 67), "gray", sides=8), *[box(stops[k], 63.4, LANE - 1.6, stops[k] + 9, 64.4, LANE + 1.6, "bright", turn=("y", 72 * n, (stops[k], 0, LANE))) for n in range(5)]], spin("y", (stops[k], 0, LANE), .8 + .1 * k)) for k in (2, 3, 4)]
    # the gantry: down into the flask, up, forward over the belt, down, back
    z = slide((0, 0, -1), curve(TAKT, [(0, 0), (1.5, 0), (2.5, LANE - 30), (3.2, LANE - 30), (4.4, 0), (TAKT, 0)], ease=True))
    y = slide((0, -1, 0), curve(TAKT, [(0, 26), (.5, 38), (.8, 38), (1.5, 0), (2.4, 0), (2.9, 40), (3.2, 40), (3.6, 10), (4.4, 0), (TAKT, 26)], ease=True))
    bridge = group([box(open_x - 24, 100, LANE - 5, open_x + 30, 106, LANE + 5, "red"), box(open_x - 7, 84, LANE - 7, open_x + 7, 104, LANE + 7, "green_rivet")], z)
    mast = group([box(open_x - 3, 70, LANE - 3, open_x + 3, 110, LANE + 3, "bright"), box(open_x - 12, 66, LANE - 4, open_x + 12, 70, LANE + 4, "graphite"), *[box(open_x + s - 1.2, 56, LANE - 3, open_x + s + 1.2, 66, LANE + 3, "brass") for s in (-10, 10)]], y, z)
    casting = lambda x, h, c, tex: [drum("y", (x, 0, c), 8.4, (h, h + 6), tex, sides=16), drum("y", (x, 0, c), 4, (h + 6, h + 12), tex, hollow=2, sides=12), *[box(x - 1, h, c + 6, x + 1, h + 4, c + 10, tex, turn=("y", 60 * n, (x, 0, c))) for n in range(6)]]
    held = group(casting(open_x, 56, LANE, "steel"), shown((open_x, 60, LANE), TAKT, .7, 3), y, z, when=RUN)
    lying = group(casting(open_x, BED + 1, LANE, "steel"), shown((open_x, 24, LANE), TAKT, 0, .7), when=RUN)
    out = [group(casting(open_x + 20 * k, 15.6, 30, "steel"), shown((open_x + 20 * k, 18, 30), TAKT, 3 if k == 0 else 0, TAKT if k < 2 else 3.6), slide((1, 0, 0), curve(TAKT, [(0, 0), (3.2, 0), (4.8, 20), (TAKT, 20)], ease=True)), when=RUN) for k in range(3)]
    grit = [group([box(open_x - 8 + 5 * k, 12, LANE - 4 + 3 * (k % 3), open_x - 5 + 5 * k, 15, LANE - 1 + 3 * (k % 3), "light")], shown((open_x - 6 + 5 * k, 13, LANE), TAKT, .1 * k, 1.4 + .1 * k), slide((0, -1, 0), curve(TAKT, [(0, 0), (1.5, 10), (TAKT, 10)])), when=RUN) for k in range(4)]
    return rig((18, 7, 7), group(still), moulds, pour, press, fans, bridge, mast, held, lying, out, grit, sparks((pour_x, BED + 19, LANE), TAKT, .8, 16, count=7, life=.8, up=9), puffs((stops[4] + 14, 78, LANE + 30), 10, 4, 3, 3, "puff", (4, 0)), lamp(30, 99, LANE))


RIGS = {f.__name__: f for f in (melt_shop, moulding_line)}
BLOCKS = {"melter_t5": "melt_shop", "caster_t5": "moulding_line"}
CELLS = "shape"
