"""Furnaces, coolers, melters and casters of the steam and electric ages, several blocks each."""
from pack_rig_kit import box, curve, drum, gear, group, lamp, puffs, rig, shown, slide, sparks, spin, swell, swing, wheel
from pack_rigs_hearth import flames
from pack_rigs_process import engine

RUN = ["run"]


def walking_furnace():
    """A brick tunnel: a steam ram pushes cold bars in at one end, glowing ones roll out at the other. 4 x 3 x 2."""
    beat = 4.0
    fixed, moving = engine(8, 25, rod=1.2)
    still = group([
        box(0, 0, 0, 64, 2.4, 32, "cast_rivet"), box(0, 2.4, 0, 64, 3, 1, "hazard"), box(16, 2.4, 8, 50, 9, 30, "brick"), box(16, 9, 26, 50, 24, 30, "brick"), box(16, 20, 8, 50, 24, 26, "brick"), box(14, 24, 7, 52, 27, 31, "cast_rivet"), *[box(x, 2.4, 6.6, x + 2.4, 27, 8.4, "cast_rivet") for x in (15, 27, 37.4, 48.6)], *[box(x, 9, 7.4, x + 1.4, 20, 26, "brick") for x in (16, 48.6)],
        box(17.4, 9, 9, 48.6, 9.4, 26, "ember", glow=True), box(17.4, 10, 24.6, 48.6, 20, 26, "dull", glow=True), *[box(16, 11.4, z, 63, 12.2, z + 1.4, "steel") for z in (11, 19)], *[box(x, 2.4, z, x + 1.6, 11.4, z + 1.4, "cast") for x in (54, 61) for z in (11, 19)],
        drum("y", (43, 0, 26), 4, (27, 46), "brick", "soot", sides=14), *[drum("y", (43, 0, 26), 4.5, (y, y + 1.4), "cast", sides=14) for y in (27, 36, 44.6)], box(53, 2.4, 1.4, 63, 8, 9, "timber"), *[box(54 + 3 * k, 7, 2.4, 56 + 3 * k, 9.4, 8.4, "dull", glow=True) for k in range(3)],
        box(2, 2.4, 9, 14, 11.4, 19, "green_rivet"), *fixed,
    ])
    step = curve(beat, [(0, 0), (1.2, 7), (1.6, 7), (2.4, 0), (beat, 0)], ease=True)
    ram = group([drum("x", (0, 14, 15), 1.4, (-1, 12), "bright", sides=10), box(9.4, 12, 10, 11.4, 16.4, 20, "steel_rivet")], slide((1, 0, 0), step))
    cylinder = group([drum("x", (0, 14, 15), 3.4, (1, 6), "red", "brass", sides=14)])
    move = slide((1, 0, 0), curve(beat, [(0, 0), (1.2, 7), (beat, 7)], ease=True))
    bars = [group([box(12.4 + 7 * k, 12.2, 9.6, 16 + 7 * k, 15.4, 21, t, glow=g)], move, when=w) for k, (t, g) in enumerate((("steel", False), ("steel", False), ("dull", True), ("dull", True), ("hot", True), ("hot", True), ("hot", True))) for w in (RUN,)]
    return rig((4, 3, 2), still, cylinder, ram, bars, moving, flames([(22, 9.4, 23), (29, 9.4, 23), (36, 9.4, 23), (43, 9.4, 23)], tall=7, wide=1.6), puffs((43, 47, 26), 16, 5, 3.4, 2.4, "smoke", (4, 1)), lamp(20, 27, 12))


def blower():
    """A steam engine spins a big fan that blows through a wall of copper pipe. 3 x 3 x 2."""
    at, beat = (17, 26, 0), 6.0
    fixed, moving = engine(41, 25, rod=.9)
    still = group([
        box(0, 0, 0, 48, 2.4, 32, "cast_rivet"), box(34, 2.4, 0, 48, 3, 1, "hazard"), box(1, 2.4, 14, 33, 8, 27, "green_rivet"), box(1, 8, 14, 4, 44, 27, "green_rivet"), box(30, 8, 14, 33, 44, 27, "green_rivet"), box(1, 42, 14, 33, 46, 27, "green_rivet"), drum("z", at, 14.6, (21, 24), "cast", hollow=13, sides=24),
        *[drum("x", (0, 11 + 4.4 * k, 16), 1.2, (3, 31), "copper", sides=8) for k in range(7)], *[box(x, 11 + 4.4 * k, 15, x + 1.6, 15.4 + 4.4 * k, 17, "copper") for k in range(6) for x in ((4,) if k % 2 else (28.4,))], *[box(x, 8, 15.6, x + .5, 42, 16.4, "bright") for x in (8, 12, 16, 20, 24)],
        *[box(x, 2.4, z, x + 1.6, 9, z + 1.6, "cast") for x in (3, 29) for z in (2, 10)], *[box(3, 9, z, 30.6, 10, z + 1.2, "steel") for z in (2, 4.8, 7.6, 10.4)], *fixed, box(34, 2.4, 3, 46, 9, 13, "timber"), box(35, 8.4, 4, 45, 9.6, 12, "steel"),
    ])
    fan = group([drum("z", at, 3, (19, 28), "brass", sides=12), *[box(17, 24, 21, 29.4, 28, 22, "bright", turn=("z", 60 * k, at)) for k in range(6)], drum("z", at, 5, (28, 31), "red", sides=16), box(13, 25.4, 31, 21, 26.6, 31.4, "brass")], spin("z", at, 1.0))
    belt = group([box(17, y, 29, 42, y + .7, 30.6, "leather") for y in (21.4, 30)])
    bars = []
    for k in range(4):
        x = 5 + 6.4 * k
        for t, g, a, b in (("hot", True, .2, 2), ("dull", True, 2, 3.8), ("steel", False, 3.8, 5.8)):
            bars.append(group([box(x, 10, 2, x + 4, 13, 11.6, t, glow=g)], shown((x + 2, 10, 7), beat, a, b, phase=1.5 * k), when=RUN))
    wind = [group([box(6 + 3.4 * k, 14 + k * 5 % 22, 12, 6.8 + 3.4 * k, 14.8 + k * 5 % 22, 14, "puff")], slide((0, -.5, -1), curve(1.2, [(0, 0), (1.2, 13)], phase=.17 * k)), swell((6.4 + 3.4 * k, 14.4 + k * 5 % 22, 13), curve(1.2, [(0, 0), (.2, 1), (1.2, 0)], phase=.17 * k)), when=RUN) for k in range(7)]
    return rig((3, 3, 2), still, fan, belt, bars, wind, moving, lamp(5, 46, 20))


def frost_tunnel():
    """Parts ride a belt through a frosted tunnel under a row of fans. 5 x 3 x 2."""
    y, beat = 15, 6.0
    still = group([
        box(0, 0, 0, 80, 2.4, 32, "graphite"), box(0, 2.4, 0, 80, 3, 1, "hazard"), *[box(x, 2.4, z, x + 2.4, y - 3, z + 2, "gray") for x in (3, 38, 75) for z in (6, 21)], box(1, y - 2, 7, 79, y, 22, "belt"), *[box(0, y - 4, z, 80, y + 1.6, z + 1.4, "white") for z in (5.4, 22)], box(0, y - 2.4, 5, 80, y - 1.4, 5.5, "cyan", glow=True),
        box(16, y + 1.6, 23.4, 64, 34, 30, "white"), box(16, 32, 5, 64, 38, 30, "white"), *[box(x, y + 1.6, 5, x + 2.4, 32, 23.4, "white") for x in (16, 61.6)], *[box(x, 28, 5.2, x + 12.6, 32, 6, "froth") for x in (18.8, 33.4, 48)], box(18.4, y + 1.6, 22.4, 61.6, 32, 23.4, "froth"), *[box(20 + 5 * k, 26 - k * 3 % 5, 5.4, 21.4 + 5 * k, 28, 6.4, "ceramic") for k in range(8)],
        *[drum("y", (x, 0, 17), 5.6, (38, 40), "graphite", hollow=4.8, sides=18) for x in (26, 40, 54)], box(66, 2.4, 24, 79, 40, 31.6, "white"), box(67.4, 24, 23.4, 77.6, 36, 24.1, "screen", glow=True), box(66, 40, 24, 79, 41.4, 31.6, "graphite"), *[drum("x", (0, 42, z), 1.2, (58, 72), "copper", sides=8) for z in (26, 29)], drum("y", (8, 0, 27), 4.6, (2.4, 34), "white", "graphite", sides=16), drum("x", (0, 30, 27), 1.2, (8, 17), "copper", sides=8),
    ])
    fans = [group([drum("y", (x, 0, 17), 1.4, (38, 41), "gray", sides=8), *[box(x, 39, 16, x + 4.6, 39.6, 18, "bright", turn=("y", 90 * k, (x, 0, 17))) for k in range(4)]], spin("y", (x, 0, 17), .7 + .1 * n)) for n, x in enumerate((26, 40, 54))]
    ends = [group([drum("z", (x, y - 1.6, 0), 1.9, (7, 22), "graphite", "bright", sides=12), box(x - .4, y - 1.6, 6.4, x + .4, y, 7, "cyan")], spin("z", (x, y - 1.6, 0), 1.2)) for x in (1.9, 78.1)]
    parts = []
    for n in range(5):
        phase = beat * n / 5
        go = slide((1, 0, 0), curve(beat, [(0, 0), (beat, 74)], phase=phase))
        for t, g, a, b in (("hot", True, .1, 1.6), ("dull", True, 1.6, 2.8), ("steel", False, 2.8, 4.4), ("ceramic", False, 4.4, 5.9)):
            parts.append(group([box(1, y, 11, 6, y + 4.4, 18, t, glow=g), drum("y", (3.5, 0, 14.5), 1.6, (y + 4.4, y + 6), t, sides=10, glow=g)], shown((3.5, y, 14.5), beat, a, b, phase=phase), go, when=RUN))
    mist = [p for x in (13, 65) for p in puffs((x, y + 3, 9), 5, 3, 2, 1.6, "puff", (0, -5))]
    return rig((5, 3, 2), still, fans, ends, parts, mist, lamp(20, 38, 26))


def cupola():
    """A riveted shaft furnace, fed by a skip on rails and tapped at the foot. 3 x 4 x 2."""
    beat, at = 8.0, (15, 0, 18)
    fixed, moving = engine(41, 12, rod=1.0)
    still = group([
        box(0, 0, 0, 48, 2.4, 32, "stone"), box(0, 2.4, 0, 48, 3, 1, "hazard"), *[box(15 - 1.6, 2.4, 26, 15 + 1.6, 8, 30, "cast_rivet", turn=("y", 90 * k + 45, at)) for k in range(4)], drum("y", at, 12, (8, 24), "steel_rivet", "cast_rivet", sides=20), drum("y", at, 13.4, (12, 17), "green_rivet", sides=20), drum("y", at, 10.6, (24, 52), "steel_rivet", "soot", sides=20), *[drum("y", at, 11.2, (y, y + 1.6), "cast", sides=20) for y in (23.6, 37)], drum("y", at, 11.6, (50, 54), "cast_rivet", hollow=8, sides=20),
        # peep holes and tap spout
        *[box(15 - 1.4, 18.4, 5.8, 15 + 1.4, 21, 7.4, "fire", glow=True, turn=("y", d, at)) for d in (-38, 0, 38)], box(12.6, 8.4, .6, 17.4, 9.6, 7, "brick"), box(13.6, 9.6, .6, 16.4, 9.9, 7, "soot"), *[box(x, 9.6, .6, x + 1, 11, 7, "brick") for x in (12.6, 16.4)],
        # wind pipe from the blower
        drum("x", (0, 14.4, 20), 2.4, (26, 40), "copper", sides=12), drum("x", (0, 12, 25), 6, (33, 38), "green_rivet", "green", sides=18), box(32, 2.4, 20, 39, 7, 30, "cast"),
        # skip rails
        *[box(26, 2.4, z, 28, 60, z + 1.4, "cast", turn=("z", -2, (27, 2, 0))) for z in (12, 24)], *[box(25.4, 6 + 9 * k, 12, 27, 7 + 9 * k, 25, "cast") for k in range(6)], *fixed,
    ])
    lift = curve(beat, [(0, 0), (.6, 0), (3, 45), (4.6, 45), (7, 0), (beat, 0)], ease=True)
    skip = group([box(27, 4, 13.6, 35, 5, 24, "steel_rivet"), *[box(27, 5, z, 35, 11, z + 1, "steel_rivet") for z in (13.6, 23)], *[box(x, 5, 14.6, x + 1, 11, 23, "steel_rivet") for x in (27, 34)]], swing("z", (27, 6, 0), curve(beat, [(0, 0), (3, 0), (3.5, 60), (4.2, 60), (4.7, 0), (beat, 0)], ease=True)), slide((0, 1, 0), lift))
    load = group([box(28.4, 6, 15, 33.6, 12, 22.6, "ore")], shown((31, 6, 19), beat, 0, 3.4), slide((0, 1, 0), lift), when=RUN)
    spill = [group([box(20, 57, 15 + 3 * k, 23, 60, 18 + 3 * k, "ore")], shown((21.5, 58, 16.5 + 3 * k), beat, 3.4, 4.2), slide((-.5, -1, 0), curve(beat, [(0, 0), (3.4, 0), (4.2, 8), (beat, 8)])), when=RUN) for k in range(2)]
    ladle_ = group([drum("y", (15, 0, 3.4), 3, (2.4, 7), "cast_rivet", hollow=2.4, sides=14), drum("y", (15, 0, 3.4), 2.5, (2.6, 5.8), "hot", sides=14, glow=True)])
    tap = group([box(14.2, 6, .2, 15.8, 9.8, 1.2, "fire", glow=True), box(13.8, 9.8, .6, 16.2, 10.4, 7, "hot", glow=True)], swell((15, 9.8, 1), curve(1.2, [(0, .92), (.6, 1.06), (1.2, .92)])), when=RUN)
    fan = group([*wheel("x", (0, 12, 25), 4.6, (38, 39.4), "red", "brass", 6, hub=1.2, thick=1.2, sides=16)], spin("x", (0, 12, 25), .8))
    return rig((3, 4, 2), still, skip, load, spill, ladle_, tap, fan, moving, flames([(12, 52, 16), (17, 52, 20), (14, 52, 21)], tall=6, wide=1.8), puffs((15, 58, 18), 14, 5, 3.4, 3, "smoke", (-4, 1)), lamp(44, 2.4, 28))


def induction_melter():
    """A copper coil lights up a crucible, which tips forward and pours. 4 x 3 x 2."""
    beat, pivot = 8.0, (0, 27, 6)
    tip = swing("x", pivot, curve(beat, [(0, 0), (4, 0), (5.2, -38), (6.6, -38), (7.6, 0), (beat, 0)], ease=True))
    at = (22, 0, 17)
    still = group([
        box(0, 0, 0, 64, 2.4, 32, "graphite"), box(0, 2.4, 0, 64, 3, 1, "hazard"), *[box(x, 2.4, 3, x + 3, 28, 10, "green_rivet") for x in (3, 38)], *[box(x, 24, 3, x + 3, 30, 10, "green") for x in (3, 38)], *[box(x, 2.4, 24, x + 3, 16, 31, "green_rivet") for x in (3, 38)],
        box(44, 2.4, 6, 63, 42, 31, "white"), box(44, 42, 6, 63, 44, 31, "graphite"), box(46, 26, 5.4, 61, 38, 6.1, "screen", glow=True), box(46, 8, 5.4, 61, 21, 6.1, "vent"), box(44, 23, 5.4, 63, 24.2, 6.1, "cyan", glow=True), *[drum("x", (0, y, 24), 1.4, (36, 45), "copper", sides=10) for y in (12, 18)],
        box(14, 2.4, 1, 30, 3.4, 9, "cast"), *[box(x, 3.4, 1, x + 1.2, 6, 9, "cast") for x in (14, 28.8)],
    ])
    body = [box(8, 8, 8, 36, 10.6, 28, "cast_rivet"), box(8, 27, 7, 36, 30.4, 28, "cast_rivet"), *[box(x, 10.6, z, x + 2.4, 27, z + 2.4, "cast_rivet") for x in (8, 33.6) for z in (8, 25.6)], drum("y", at, 8.2, (10.6, 32), "ceramic", hollow=6.4, sides=18), *[drum("y", at, 9.8, (12 + 2.6 * k, 13.7 + 2.6 * k), "copper", hollow=8.3, sides=20) for k in range(6)], drum("y", at, 6.5, (12, 29.6), "hot", sides=18, glow=True), box(19.4, 30, 3, 24.6, 31.4, 11, "ceramic"), *[box(x, 31.4, 3, x + 1, 33, 9.6, "ceramic") for x in (19.4, 23.6)], drum("x", pivot, 1.8, (3, 41), "bright", sides=10)]
    coil = group([drum("y", at, 10.1, (12.3 + 2.6 * k, 13.4 + 2.6 * k), "spark", hollow=9.4, sides=20, glow=True) for k in range(6)], swell((22, 20, 17), curve(1, [(0, .985), (.5, 1.015), (1, .985)])), shown((22, 20, 17), beat, .2, 4), tip, when=RUN)
    jack = [group([drum("y", (x, 0, 21), 1.4, (4, 14), "bright", sides=10)], slide((0, 1, 0), curve(beat, [(0, 0), (4, 0), (5.2, 9), (6.6, 9), (7.6, 0), (beat, 0)], ease=True))) for x in (11, 33)]
    pots = group([drum("y", (x, 0, 21), 2.4, (2.4, 12), "red", "brass", sides=12) for x in (11, 33)])
    pour = group([box(20.6, 4.4, 1.4, 23.4, 27, 3.4, "fire", glow=True)], shown((22, 4.4, 2.4), beat, 5, 6.7), when=RUN)
    pool = group([box(15.2, 3.4, 1.4, 28.8, 4.8, 8.6, "hot", glow=True)], swell((22, 3.4, 5), curve(beat, [(0, .1), (5.2, .1), (6.6, 1), (7.8, .9), (beat, .1)])), when=RUN)
    return rig((4, 3, 2), still, group(body, tip), coil, pots, jack, pour, pool, sparks((22, 5, 2), beat, 5.4, 9, count=8, life=.9, up=5), puffs((22, 33, 17), 11, 4, 3.2, 2, "puff"), lamp(48, 44, 24))


def casting_wheel():
    """A wheel of moulds turns under a ladle: fill, cool, tip out. 3 x 3 x 2."""
    turn, at = 12.0, (17, 0, 16)
    fixed, moving = engine(41, 24, rod=1.0)
    still = group([
        box(0, 0, 0, 48, 2.4, 32, "cast_rivet"), box(34, 2.4, 0, 48, 3, 1, "hazard"), drum("y", at, 6, (2.4, 9), "green_rivet", sides=16), drum("y", at, 13.6, (7.6, 9), "cast", hollow=11, sides=24), *[box(17 + 11, 2.4, 15, 17 + 13, 7.6, 17, "cast", turn=("y", 90 * k + 20, at)) for k in range(4)],
        # ladle arm at the back
        box(14, 2.4, 29, 20, 40, 31.6, "green_rivet"), box(14.6, 36, 22, 19.4, 40, 31.6, "green"), box(35, 2.4, 3, 47, 8, 14, "timber"), *[box(36 + 3.4 * k, 7.4, 4 + 5 * j, 39 + 3.4 * k, 9.6 + j * .6, 8 + 5 * j, "ingot") for k in range(3) for j in range(2)], drum("y", (4, 0, 28), 1.2, (2.4, 24), "copper", sides=8), box(3, 22, 18, 5, 24, 29, "copper"), box(29, 8, 6, 37, 9, 11, "bright", turn=("z", -18, (29, 9, 0))), *fixed,
    ])
    wheel_ = [drum("y", at, 14.6, (9, 11), "green_rivet", sides=24), drum("y", at, 4, (11, 15), "brass", sides=12), *gear("y", at, 12.4, (7, 8.8), "brass", 24, 1.2)[1:]]
    for k in range(8):
        go = ("y", 45 * k, at)
        wheel_ += [box(14, 11, 24, 20, 12, 30, "cast", turn=go), *[box(x, 12, 24, x + 1, 14.4, 30, "cast", turn=go) for x in (14, 19)], *[box(15, 12, z, 19, 14.4, z + 1, "cast", turn=go) for z in (24, 29)]]
    fills = []
    for k in range(8):
        # mould k passes the ladle (south, +z) first, then cools for most of a turn
        phase = turn * k / 8
        for t, g, a, b in (("hot", True, .2, 3.4), ("dull", True, 3.4, 6), ("ingot", False, 6, 9)):
            fills.append(group([box(15, 12, 25, 19, 13.8, 29, t, glow=g)], shown((17, 12, 27), turn, a, b, phase=phase), spin("y", at, turn, phase=45 * k), when=RUN))
    ladle_ = group([drum("y", (17, 0, 25), 4.2, (24, 32), "cast_rivet", hollow=3.4, sides=14), drum("y", (17, 0, 25), 3.5, (24.4, 31), "hot", sides=14, glow=True), drum("y", (17, 0, 25), 4.6, (30.6, 32), "steel", hollow=3.4, sides=14), drum("y", (17, 0, 25), 1, (22.6, 24.4), "brass", sides=8), *[box(x, 31, 24.4, x + 1, 37, 25.6, "steel") for x in (12.4, 20.6)]])
    pour = group([box(16.3, 13, 26, 17.7, 23, 27.4, "fire", glow=True)], shown((17, 13, 26.7), turn / 8, .1, 1), when=RUN)
    return rig((3, 3, 2), still, group(wheel_, spin("y", at, turn)), fills, ladle_, pour, moving, puffs((5, 21, 17), 7, 4, 2.4, 1.6, "puff", (0, -2)), lamp(17, 40, 28))


def die_caster():
    """Steel dies clamp on a guide frame, a plunger shoots metal in, a finished part drops out. 5 x 3 x 2."""
    beat, y, z = 5.0, 22, 15
    still = group([
        box(0, 0, 0, 80, 2.4, 32, "graphite"), box(0, 2.4, 0, 80, 3, 1, "hazard"), box(4, 2.4, 5, 60, 9, 26, "green_rivet"), *[box(x, 9, 4, x + 5, 38, 27, "green_rivet") for x in (6, 44)], *[drum("x", (0, a, b), 1.5, (8, 48), "bright", sides=10) for a in (12, 35) for b in (7, 24)], *[drum("x", (0, a, b), 2.4, (x, x + 1.6), "brass", sides=8) for a in (12, 35) for b in (7, 24) for x in (4.4, 49)],
        # fixed die, shot sleeve and furnace
        box(38, 13, 8, 44, 32, 23, "steel_rivet"), drum("x", (0, y, z), 2.2, (49, 58), "bright", hollow=1.4, sides=12), drum("x", (0, y, z), 4, (66, 79), "red", "brass", sides=14), box(68, 2.4, 9, 78, 18, 21, "gray"), box(52, 9, 20, 66, 24, 31, "white"), drum("y", (59, 0, 25.6), 4.4, (24, 25.4), "ceramic", hollow=3.4, sides=14), drum("y", (59, 0, 25.6), 3.5, (22, 24.8), "hot", sides=14, glow=True),
        # clamp cylinder
        drum("x", (0, y, z), 5, (0, 6), "green", "brass", sides=16), box(20, 2.4, .6, 38, 4, 12, "bright", turn=("x", -10, (0, 4, 12))), box(1, 28, 27, 14, 46, 31.6, "white"), box(2, 32, 26.4, 13, 43, 27.1, "screen", glow=True), box(3, 2.4, 27, 12, 28, 31.6, "gray"), box(8, 38, 9, 48, 40, 22, "gray"), box(10, 38.4, 8.4, 46, 39.4, 9.1, "cyan", glow=True),
    ])
    clamp = slide((1, 0, 0), curve(beat, [(0, 0), (.8, 9), (3, 9), (3.8, 0), (beat, 0)], ease=True))
    die = group([box(14, 11, 6, 18, 36, 25, "green_rivet"), box(18, 13, 8, 29, 32, 23, "steel_rivet"), *[box(20, a, 7.4, 27, a + 1.4, 8.1, "brass") for a in (17, 26)], *[box(28.4, a, 10, 29.2, a + 5, 21, "graphite") for a in (16, 24)]], clamp)
    links = group([drum("x", (0, y, z), 2, (4, 15), "bright", sides=10)], clamp)
    shot = group([drum("x", (0, y, z), 1.3, (54, 68), "steel", sides=10), drum("x", (0, y, z), 1.8, (62, 64), "brass", sides=10)], slide((-1, 0, 0), curve(beat, [(0, 0), (1, 0), (1.3, 5), (2.4, 5), (3.2, 0), (beat, 0)])))
    spoon = group([box(57, 26, 14, 60, 28, 28, "graphite"), drum("y", (58.5, 0, 14), 2, (25, 28), "cast", "hot", sides=10)], swing("y", (58.5, 0, 25.6), curve(beat, [(0, 0), (.9, 0), (2, 110), (3, 110), (4.4, 0), (beat, 0)], ease=True)))
    flash = group([box(37.4, 14, 7.4, 38.6, 31, 23.6, "hot", glow=True)], shown((38, 22, 15), beat, 1.2, 1.9), when=RUN)
    fall = curve(beat, [(0, 0), (3.6, 0), (4, 14), (4.5, 16), (beat, 16)])
    part = [group([drum("x", (0, y, z), 5, (33, 37), t, sides=8, glow=g), *[box(33.4, y + 4, z - 1, 36.6, y + 7, z + 1, t, turn=("x", 90 * k, (0, y, z)), glow=g) for k in range(4)]], shown((35, y, z), beat, a, b), slide((0, -1, 0), fall), slide((0, 0, -1), curve(beat, [(0, 0), (4, 0), (4.6, 9), (beat, 9)])), when=RUN) for t, g, a, b in (("dull", True, 3.1, 4), ("ingot", False, 4, 4.8))]
    return rig((5, 3, 2), still, die, links, shot, spoon, flash, part, puffs((36, 33, 15), 9, 4, beat / 2, 2, "puff"), lamp(26, 40, 15))


RIGS = {f.__name__: f for f in (walking_furnace, blower, frost_tunnel, cupola, induction_melter, casting_wheel, die_caster)}
BLOCKS = {
    "furnace_t3": "walking_furnace", "cooler_t3": "blower", "cooler_t4": "frost_tunnel", "melter_t3": "cupola",
    "melter_t4": "induction_melter", "caster_t3": "casting_wheel", "caster_t4": "die_caster",
}
