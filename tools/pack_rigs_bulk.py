"""The parallel furnace taken apart: a hearth section per station (brick, arc or plasma), a charging tower
that feeds them and a section that casts what they melt. Sections stand side by side along x."""
import math

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, shown, slide, sparks, spin, swell, swing
from pack_rigs_chip import cabinet
from pack_rigs_heavy import desk
from pack_rigs_power import pulse
from pack_rigs_works import rail

RUN = ["run"]
SIZE = (7, 6, 9)
W, H, D = (16 * n for n in SIZE)
MID = 56


def riding(solid, at, way, reach, period, count):
    """Copies of a solid riding `reach` along `way`, evenly spaced; each fades out at the end."""
    return [group([solid], slide(way, curve(period, [(0, 0), (period, reach)], phase=period * k / count)), swell(at, curve(period, [(0, 0), (.3, 1), (period - .3, 1), (period, 0)], phase=period * k / count)), when=RUN) for k in range(count)]


def brick_hearth():
    """A bay of a long brick hearth, open at both ends: bars drift past the sight slot, flame under a sprung roof. 5 x 6 x 6."""
    w = 80
    still = [
        box(0, 0, 0, w, 1.6, 96, "stone"), box(0, 1.6, 13, w, 2, 14.4, "hazard"), box(0, 1.6, 30, w, 8, 92, "stone"),
        # front wall with a sight slot, back wall, glowing bed
        box(0, 8, 32, w, 19, 40, "brick"), box(0, 31, 32, w, 46, 40, "brick"), *[box(x, 19, 32, x + 5, 31, 40, "brick") for x in (0, 25, 50, 75)], box(0, 8, 82, w, 46, 90, "brick"), box(0, 12, 40, w, 14, 82, "hot", glow=True),
        # roof in four courses, buckstays and tie rods
        *[box(0, 46 + b, 32 + a, w, 52 + b, 90 - a, "brick") for a, b in ((-1, 0), (6, 5), (14, 9), (22, 12))],
        *[box(x, 1.6, z, x + 5, 68, z + 4, "cast_rivet") for x in (6, 69) for z in (27, 91)], *[drum("z", (x + 2.5, 65, 0), 1.4, (26, 96), "steel", sides=8) for x in (6, 69)],
        # gas main with a burner over each window, valve wheels
        drum("x", (0, 40, 24), 3, (0, w), "copper", sides=12), *[drum("z", (x, 40, 0), 1.6, (24, 33), "copper", sides=8) for x in (15, 40, 65)], *[drum("y", (x, 0, 24), 2.4, (43, 44), "red", hollow=1.6, sides=10) for x in (15, 40, 65)], *[box(x - .5, 42, 23.5, x + .5, 44, 24.5, "steel") for x in (15, 40, 65)],
        # flue on the back half of the roof
        box(30, 62, 54, 50, 70, 74, "cast_rivet"), drum("y", (40, 0, 64), 8, (70, 92), "brick", "soot", hollow=5.6, sides=18), drum("y", (40, 0, 64), 9, (78, 81), "cast_rivet", hollow=7, sides=18),
        # operator's stand on the home cell
        box(34, 1.6, 2, 46, 15, 10, "cast_rivet"), box(33, 15, 1, 47, 16.4, 11, "graphite"), drum("z", (40, 11, 0), 3, (1.2, 2), "gauge", sides=14), *[box(x, 16.4, 5, x + 1.4, 20, 6.4, "brass") for x in (35.5, 43)],
    ]
    bars = riding(box(1, 15, 46, 9, 19, 76, "hot", glow=True), (5, 17, 61), (1, 0, 0), 70, 7, 5)
    flame = [pulse([box(x - 6, 24, 50, x + 6, 34 + 3 * (k % 2), 72, "fire", glow=True)], (x, 30, 61), 1.1, .3 * k, .3) for k, x in enumerate((14, 40, 66))]
    jets = [pulse([box(x - 1.6, 32, 40, x + 1.6, 36, 47, "cyan", glow=True)], (x, 34, 40), .5, .15 * k, .2) for k, x in enumerate((15, 40, 65))]
    return rig((5, 6, 6), group(still), bars, flame, jets, puffs((40, 88, 64), 6, 4, 2.6, 4.4, "smoke"), lamp(73, 68, 29))


def arc_hearth():
    """Three carbon pillars dip into a steel pot, each in its turn, and the bath answers with light. 7 x 6 x 9."""
    c = (MID, 0, 76)
    still = [
        box(0, 0, 0, W, 1.6, D, "gray"), box(0, 1.6, 13, W, 2, 14.4, "hazard"), box(8, 1.6, 34, 104, 8, 120, "graphite"),
        # pot, water panels, roof ring
        drum("y", c, 42, (8, 14), "cast_rivet", sides=32), drum("y", c, 40, (14, 46), "graphite", hollow=33, sides=32), *[drum("y", c, 42, (h, h + 3), "steel", hollow=39, sides=32) for h in (20, 30, 40)], drum("y", c, 33, (14, 26), "brick", sides=32), drum("y", c, 32.6, (26, 27), "hot", sides=32, glow=True), drum("y", c, 43, (46, 50), "red", hollow=28, sides=32), drum("y", c, 30, (48, 53), "ceramic", hollow=19, sides=32),
        *[box(c[0] + 38, 18, c[2] - 5, c[0] + 43, 40, c[2] + 5, "copper", turn=("y", 30 * k, c)) for k in range(12) if k not in (3, 9)],
        # three masts behind and the bus bars from the transformer room
        *[box(x - 4, 1.6, 122, x + 4, 94, 130, "white") for x in (24, 56, 88)], box(18, 88, 121, 94, 94, 131, "white"), box(17, 90, 120.4, 95, 91.4, 121.1, "cyan", glow=True), box(6, 1.6, 131, 106, 56, 143, "green_rivet"), *[box(12 + 8 * k, 12, 142.6, 17 + 8 * k, 44, 143.4, "vent") for k in range(12)], *[drum("y", (x, 0, 137), 3, (56, 66), "ceramic", sides=12) for x in (24, 56, 88)],
        # working platform down both sides
        *[box(a, 28, 34, a + 12, 30, 118, "vent") for a in (0, 100)], *[box(a, 1.6, z, a + 3, 28, z + 3, "gray") for a in (2, 107) for z in (36, 74, 112)], *[box(a, 30, z, a + 1, 44, z + 1, "hazard") for a in (.4, 110.6) for z in (34, 62, 90, 117)], *[box(a, 43, 34, a + 1, 44, 118, "hazard") for a in (.4, 110.6)],
        *cabinet(4, 1.6, 17, 24, 30, 29), box(7, 14, 16.4, 21, 26, 17.1, "screen", glow=True), *cabinet(88, 1.6, 17, 108, 30, 29), *[box(91, 8 + 4 * k, 16.4, 105, 10 + 4 * k, 17.1, "vent") for k in range(4)],
        *desk(48),
    ]
    poles = []
    for k, (x, z) in enumerate(((MID - 11, 70), (MID + 11, 70), (MID, 88))):
        dip = slide((0, -1, 0), curve(4.5, [(0, 0), (.9, 14), (2.7, 14), (3.6, 0), (4.5, 0)], ease=True, phase=1.5 * k))
        mast = (24, 88, 56)[k]
        arm_z = 122
        arm = [box(min(x, mast) - 3, 82, z - 3, max(x, mast) + 3, 86, z + 3, "copper"), box(mast - 3, 82, z - 3, mast + 3, 86, arm_z + 2, "copper"), box(mast - 6, 78, 118, mast + 6, 90, 122, "red")]
        poles.append(group([drum("y", (x, 0, z), 5.4, (43, 92), "graphite", sides=16), *[drum("y", (x, 0, z), 5.7, (h, h + 1), "steel", sides=16) for h in (58, 72)], drum("y", (x, 0, z), 8, (78, 86), "brass", sides=16), *arm], dip))
        poles.append(group([drum("y", (x, 0, z), 5.6, (41, 44), "fire", sides=16, glow=True)], dip, when=RUN))
        for n in range(5):
            a = math.tau * n / 5
            bolt = box(x - .7, 26, z - .7, x + .7, 32, z + .7, "spark", turn=("z", 16 * (-1) ** n, (x, 28, z)), glow=True)
            start = 1 + .32 * n
            poles.append(group([bolt], shown((x, 28, z), 4.5, start, start + .16, phase=1.5 * k), slide((math.cos(a), 0, math.sin(a)), curve(4.5, [(0, 5), (4.5, 5)])), when=RUN))
    bath = [pulse([drum("y", c, 31, (26.4, 28), "fire", sides=32, glow=True)], (c[0], 27, c[2]), .9, 0, .08)]
    fume = [p for x in (MID - 24, MID + 24) for p in puffs((x, 54, 76), 24, 4, 2.4, 4.4, "smoke", (0, 6))]
    return rig(SIZE, group(still), poles, bath, fume, sparks((MID, 30, 76), 1.5, .3, 24, count=12, life=.9, up=20), lamp(98, 30, 23))


def plasma_hearth():
    """Molten metal hangs in the air inside a cage of torches; ore spirals up into it. 7 x 6 x 9."""
    c = (MID, 50, 80)
    ring = lambda y, r, t, tex, **k: drum("y", (MID, 0, 80), r, (y, y + t), tex, hollow=r - 4, sides=36, **k)
    still = [
        box(0, 0, 0, W, 1.6, D, "white"), box(0, 1.6, 13, W, 2, 14.2, "cyan", glow=True), drum("y", (MID, 0, 80), 50, (1.6, 6), "graphite", sides=36), ring(6, 50, 1.6, "cyan", glow=True), drum("y", (MID, 0, 80), 22, (6, 14), "white", sides=28), drum("y", (MID, 0, 80), 17, (14, 18), "copper", sides=28), drum("y", (MID, 0, 80), 10, (18, 20), "cyan", sides=24, glow=True),
        ring(88, 50, 6, "white"), drum("y", (MID, 0, 80), 22, (84, 94), "white", sides=28), drum("y", (MID, 0, 80), 17, (80, 84), "copper", sides=28), *[box(MID, 88, 77, MID + 48, 93, 83, "gray", turn=("y", 60 * k, (MID, 0, 80))) for k in range(6)],
    ]
    for k in range(6):
        turn = ("y", 60 * k, (MID, 0, 80))
        still += [box(MID + 43, 6, 75, MID + 51, 90, 85, "white", turn=turn), box(MID + 42.4, 14, 78.6, MID + 43.1, 82, 81.4, "cyan", turn=turn, glow=True), box(MID + 32, 45, 76, MID + 44, 55, 84, "graphite", turn=turn), box(MID + 27, 47.6, 77.6, MID + 32, 52.4, 82.4, "copper", turn=turn)]
    still += [
        *cabinet(3, 1.6, 17, 27, 42, 29), box(6, 24, 16.4, 24, 38, 17.1, "screen", glow=True), *cabinet(85, 1.6, 17, 109, 42, 29), box(88, 24, 16.4, 106, 38, 17.1, "screen", glow=True), *[drum("y", (x, 0, 136), 7, (1.6, 62), "white", "gray", sides=18) for x in (16, 96)], *[drum("y", (x, 0, 136), 7.4, (h, h + 2), "violet", sides=18) for x in (16, 96) for h in (16, 34, 52)], *desk(48),
    ]
    blob = lambda r, tex, op: group([drum("y", (MID, 0, 80), r, (50 - r * .5, 50 + r * .5), tex, sides=16, glow=True), drum("y", (MID, 0, 80), r * .72, (50 - r * .86, 50 + r * .86), tex, sides=14, glow=True)], *op, when=RUN)
    melt = [blob(17, "hot", [swell(c, curve(2.4, [(0, .96), (1.2, 1.05), (2.4, .96)], ease=True)), spin("y", c, 5)]), blob(17.6, "ember", [swell(c, curve(1.7, [(0, .9), (.85, .98), (1.7, .9)], ease=True)), spin("y", c, -7)])]
    cold = group([drum("y", (MID, 0, 80), 9, (20, 27), "dull", sides=14)], when=["idle", "fault"])
    beams = [group([box(MID + 15, 49, 79, MID + 27, 51, 81, "cyan", turn=("y", 60 * k, (MID, 0, 80)), glow=True)], shown((MID, 50, 80), 1.2, .2 * k, min(1.2, .2 * k + .7)), when=RUN) for k in range(6)]
    halos = [group([drum("y", (MID, 0, 80), 27, (49.2, 50.8), "violet", hollow=25.6, sides=36, glow=True)], swing("x", c, curve(p, [(0, -a), (p / 2, a), (p, -a)], ease=True)), spin("y", c, p * 2), when=RUN) for p, a in ((3, 24), (4, -32))]
    ore = []
    for k in range(10):
        phase, base = 5 * k / 10, (MID + 34, 12, 80)
        lump = box(base[0] - 2, 10, 78, base[0] + 2, 14, 82, ("ore", "copper", "stone")[k % 3])
        ore.append(group([lump], swell(base, curve(5, [(0, 0), (.4, 1), (4.2, .8), (5, 0)], phase=phase)), slide((-1, 0, 0), curve(5, [(0, 0), (2.5, 6), (5, 24)], phase=phase)), slide((0, 1, 0), curve(5, [(0, 0), (5, 38)], phase=phase)), spin("y", (MID, 0, 80), 2.5, phase=36 * k), when=RUN))
    return rig(SIZE, group(still), melt, cold, beams, halos, ore, lamp(97, 42, 23))


def bulk_hopper():
    """A charging tower: buckets climb a shaft to a bin on tall legs, a shaker feeds the hearths below. 5 x 8 x 6."""
    still = [
        box(0, 0, 0, 80, 1.6, 96, "gray"), box(0, 1.6, 13, 80, 2, 14.4, "hazard"),
        # legs, braces, the bin in three courses
        *[box(x, 1.6, z, x + 5, 74, z + 5, "green_rivet") for x in (24, 71) for z in (28, 87)], *[box(24, h, z, 76, h + 3, z + 5, "green") for h in (30, 50) for z in (28, 87)], *[box(x, h, 28, x + 5, h + 3, 92, "green") for h in (30, 50) for x in (24, 71)],
        box(38, 44, 48, 62, 54, 72, "steel"), box(32, 54, 40, 68, 64, 80, "steel"), box(24, 64, 30, 76, 74, 90, "cast_rivet"), *[box(24, 74, z, 76, 104, z + 3, "steel") for z in (28, 89)], *[box(x, 74, 28, x + 3, 104, 92, "steel") for x in (24, 73)], *[box(23, h, 27, 77, h + 2.4, 93, "bright") for h in (84, 101)], box(27, 74, 31, 73, 96, 89, "ore"),
        # shaft, its head and the spill into the bin
        *[box(x, 1.6, z, x + 3, 122, z + 3, "gray") for x in (2, 19) for z in (44, 73)], *[box(2, 12 + 22 * k, z, 22, 14 + 22 * k, z + 3, "gray") for k in range(5) for z in (44, 73)], box(0, 114, 42, 34, 126, 78, "green_rivet"), box(26, 104, 50, 40, 116, 70, "green"), box(3, 1.6, 40, 21, 10, 80, "graphite"),
        # shaker pan and chute under the bin
        box(36, 22, 44, 64, 25, 90, "bright"), *[box(x, 25, 44, x + 2, 30, 90, "bright") for x in (36, 62)],
        *desk(32), *rail(4, 28, 24, 1.6), *rail(52, 78, 24, 1.6),
    ]
    buckets = [group([box(6, 12, 50, 17, 19, 70, "cast_rivet"), box(7, 19, 52, 16, 21, 68, "ore")], slide((0, 1, 0), curve(8, [(0, 0), (8, 92)], phase=2 * k)), when=RUN) for k in range(4)]
    parked = group([box(6, 12, 50, 17, 19, 70, "cast_rivet"), box(7, 19, 52, 16, 21, 68, "ore")], when=["idle", "fault"])
    lumps = riding(box(48, 25.4, 48, 53, 29.4, 53, "ore"), (50.5, 27.4, 50.5), (0, 0, 1), 34, 2.4, 4)
    drop = [group([box(47, 38, 56, 53, 43, 62, "ore")], slide((0, -1, 0), curve(1.2, [(0, 0), (.6, 12), (1.2, 12)])), swell((50, 40, 59), curve(1.2, [(0, 1), (.55, 1), (.6, 0), (1.15, 0), (1.2, 1)])), when=RUN)]
    drive = group([drum("z", (12, 121, 0), 4, (38, 42), "brass", sides=10), box(8, 120, 37, 16, 122, 38, "copper")], spin("z", (12, 121, 40), 2))
    return rig((5, 8, 6), group(still), buckets, parked, lumps, drop, drive, puffs((50, 105, 60), 8, 3, 2.4, 3.4, "puff"), lamp(28, 104, 40))


def bulk_tap():
    """Metal runs down a launder into moulds on a belt, a spray hood chills them and an arm stacks the bars. 7 x 5 x 6."""
    still = [
        box(0, 0, 0, 112, 1.6, 96, "gray"), box(0, 1.6, 13, 112, 2, 14.4, "hazard"),
        # tundish on a stand at the furnace end, launder down to the belt
        *[box(x, 1.6, z, x + 4, 34, z + 4, "cast_rivet") for x in (3, 25) for z in (48, 80)], box(1, 34, 44, 31, 50, 88, "brick"), box(0, 48, 43, 32, 52, 89, "cast_rivet"), box(4, 50, 47, 28, 52.6, 85, "hot", glow=True), box(12, 24, 32, 20, 28, 46, "brick"), box(12, 28, 32, 14, 32, 46, "brick"), box(18, 28, 32, 20, 32, 46, "brick"),
        # belt of moulds
        box(6, 10, 26, 90, 15, 42, "graphite", up="belt"), *[box(x, 1.6, 28, x + 4, 10, 40, "gray") for x in (10, 34, 58, 82)], *[drum("z", (x, 12.5, 0), 4, (25, 43), "steel", sides=12) for x in (7, 89)],
        # spray hood with its water main and drain
        box(38, 26, 22, 72, 44, 46, "green"), box(37, 43, 21, 73, 46, 47, "green_rivet"), *[box(x, 1.6, z, x + 3, 26, z + 3, "gray") for x in (38, 69) for z in (22, 43)], drum("x", (0, 50, 34), 2.6, (36, 100), "bright", sides=12), *[drum("y", (x, 0, 34), 1.4, (44, 50), "bright", sides=8) for x in (45, 55, 65)], drum("y", (100, 0, 34), 2.6, (1.6, 50), "bright", sides=12), box(43, 30, 21.4, 67, 38, 22.2, "vent"),
        # stacks of bars and the arm's base
        *[box(78 + 10 * i, 1.6 + 4 * h, 62, 86 + 10 * i, 5 + 4 * h, 88, "copper" if i % 2 else "bright") for i in range(3) for h in range(3 + i % 2)], box(75, 1.6, 60, 109, 2.4, 90, "timber"), drum("y", (60, 0, 72), 9, (1.6, 8), "graphite", sides=18), box(4, 1.6, 90, 70, 26, 95, "cast"), *[box(8 + 12 * k, 8, 89.6, 16 + 12 * k, 20, 90.2, "vent") for k in range(5)],
        *desk(48), *rail(4, 44, 20, 1.6), *rail(68, 108, 20, 1.6),
    ]
    stream = group([box(14, 28, 32, 18, 30, 48, "hot", glow=True), box(14.6, 15, 32.4, 17.4, 29, 35, "fire", glow=True)], when=RUN)
    hot = riding(box(14, 15, 29, 20, 18.4, 39, "hot", glow=True), (17, 16.6, 34), (1, 0, 0), 30, 3, 3)
    cold = riding(box(66, 15, 29, 72, 18.4, 39, "bright"), (69, 16.6, 34), (1, 0, 0), 18, 1.8, 2)
    spray = [pulse([box(x - 2.4, 18, 31, x + 2.4, 26, 37, "water")], (x, 26, 34), .8, .25 * k, .5) for k, x in enumerate((45, 55, 65))]
    turn = swing("y", (60, 8, 72), curve(4, [(0, 0), (.8, 0), (1.8, 96), (2.6, 96), (3.6, 0), (4, 0)], ease=True))
    arm = group([drum("y", (60, 0, 72), 6, (8, 22), "red", sides=16), box(56, 20, 69, 64, 44, 75, "red"), box(57, 40, 44, 63, 46, 75, "red"), box(57.6, 24, 42, 62.4, 42, 47, "graphite"), box(54, 21, 39, 66, 24, 50, "steel")], turn)
    steam = [p for x in (46, 64) for p in puffs((x, 47, 28), 14, 3, 2, 3, "puff", (0, -3))]
    return rig((7, 5, 6), group(still), stream, hot, cold, spray, arm, steam, sparks((16, 16, 33), 1.2, .1, 10, count=8, life=.6, up=8), lamp(6, 52, 56))


RIGS = {f.__name__: f for f in (brick_hearth, arc_hearth, plasma_hearth, bulk_hopper, bulk_tap)}
BLOCKS = {"bulk_furnace_t1": "brick_hearth", "bulk_furnace_t2": "arc_hearth", "bulk_furnace_t3": "plasma_hearth", "bulk_hopper": "bulk_hopper", "bulk_tap": "bulk_tap"}
