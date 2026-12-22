"""Sorting and scrap machines of the steam and electric ages, several blocks each."""
from pack_rig_kit import box, curve, drum, group, lamp, rig, slide, spin, swell, swing, wheel
from pack_rigs_process import engine, falling

RUN = ["run"]


def magnet_drum():
    """Ore falls over a drum with magnets inside: iron clings and drops behind, the rest flies ahead. 3 x 3 x 2."""
    turn, at = 3.4, (0, 24, 17)
    fixed, moving = engine(41, 25)
    still = group([
        box(0, 0, 0, 48, 3, 32, "cast_rivet"), box(0, 3, 0, 48, 3.6, 1, "hazard"), *[box(x, 3, 10, x + 3, 24, 24, "green_rivet") for x in (1, 30)], *[box(x, 21, 12.6, x + 3, 27, 21.4, "green") for x in (1, 30)],
        # hopper
        *[box(x, 24, 22, x + 2, 36, 25, "green_rivet") for x in (2, 30)], box(4, 35, 10, 30, 46, 11.4, "steel_rivet", turn=("x", -14, (0, 35, 11))), box(4, 35, 22.6, 30, 46, 24, "steel_rivet", turn=("x", 14, (0, 35, 23))), *[box(x, 35, 9, x + 1.6, 46, 25, "steel_rivet") for x in (2.6, 29.8)], box(4.2, 42, 9.4, 29.8, 43, 24.6, "ore"),
        # two bins: gangue in front, iron behind
        box(4, 3, 1.4, 30, 4, 11, "timber"), box(4, 4, 1.4, 30, 10, 2.6, "timber"), *[box(x, 4, 2.6, x + 1.2, 10, 11, "timber") for x in (4, 28.8)], box(5.2, 4, 2.6, 28.8, 7.6, 11, "stone"), box(4, 3, 12, 30, 12, 13.2, "cast"),
        box(4, 3, 14, 30, 4, 27, "steel_rivet"), box(4, 4, 25.8, 30, 10, 27, "steel_rivet"), box(5.2, 4, 14, 28.8, 7, 25.8, "ore"), *fixed,
    ])
    roll = group([drum("x", at, 9, (5, 29), "bright", "cast_rivet", sides=20), *[drum("x", at, 9.4, (x, x + 1), "steel", sides=20) for x in (5, 16.5, 28)], *[box(6, 32.6, 15.4, 28, 33.5, 18.6, "red", turn=("x", 45 * k, at)) for k in range(8)], drum("x", at, 1.8, (0, 38), "steel", sides=10), *[box(4.4, 27, 16.2, 5.1, 31, 17.8, "brass", turn=("x", 90 * k, at)) for k in range(4)]], spin("x", at, -turn))
    fly = group(wheel("x", at, 8, (34.4, 37), "red", "brass", 6, hub=2, thick=2, sides=18), spin("x", at, -turn))
    ahead = [g for k, x in enumerate((9, 15, 21, 25)) for g in falling((x, 35, 15), [(0, 0, 0, 0), (.25, 0, -2, -3), (.9, 0, -14, -9), (1.4, 0, -27, -10)], 2 + k % 2, 1.4, 1.2, "stone")]
    cling = [g for x in (11, 18, 24) for g in [group([box(x - 1.2, 33.4, 15.8, x + 1.2, 35.6, 18.2, "ore", turn=("x", 20 * x, at))], spin("x", at, -turn), when=RUN)] + falling((x, 15, 20), [(0, 0, 0, 0), (.8, 0, -8, 1)], 2, .8, 1.1, "ore")]
    return rig((3, 3, 2), still, roll, fly, moving, ahead, cling, lamp(4, 46, 17))


def belt_separator():
    """Mixed scrap rides a belt under a cross-running magnet that lifts the iron aside. 5 x 3 x 2."""
    y = 18
    still = group([
        box(0, 0, 0, 80, 2.4, 32, "graphite"), box(0, 2.4, 0, 80, 3, 1, "hazard"), *[box(x, 2.4, z, x + 3, y - 1, z + 2, "gray") for x in (6, 36, 66) for z in (5, 21)], *[box(4, y - 3, z, 72, y + 2.4, z + 1.6, "white") for z in (4, 22.4)], box(6, y - 1, 5.6, 70, y, 22.4, "belt"), box(6, y - 6, 6, 70, y - 5, 22, "belt"), box(4, y - 1.4, 3.6, 72, y - .6, 4.1, "cyan", glow=True),
        # feed hopper
        box(0, 2.4, 6, 4, 34, 21, "gray"), box(0, 30, 5, 15, 31.4, 22, "gray"), *[box(0, 31.4, z, 15, 40, z + 1.4, "steel_rivet") for z in (5, 20.6)], *[box(x, 31.4, 6.4, x + 1.4, 40, 20.6, "steel_rivet") for x in (0, 13.6)], box(1.4, 31.4, 6.4, 13.6, 37, 20.6, "coil"), box(6, 24, 8, 13, 30, 19, "steel"),
        # portal carrying the magnet
        *[box(x, 2.4, 25, x + 4, 46, 29, "green") for x in (28, 50)], *[box(x, 42, 4, x + 4, 46, 29, "green") for x in (28, 50)], box(28, 43, 10, 54, 47, 18, "gray"), box(34, 30, 6, 48, 38, 23, "red"), *[drum("y", (x, 0, 14), .8, (38, 43), "bright", sides=6) for x in (36, 46)], box(35, 32, 5.6, 47, 36, 6.1, "coil"),
        # bins
        box(33, 2.4, 25, 49, 12, 31.6, "steel_rivet"), box(34, 11.6, 26, 48, 12.6, 30.6, "ore"), box(70, 2.4, 4, 80, 11, 24, "steel_rivet"), box(71, 10.6, 5, 79, 11.8, 23, "copper"),
        box(58, 2.4, 25, 76, 33, 31.6, "white"), box(60, 19, 24.6, 74, 30, 25.1, "screen", glow=True), box(58, 33, 25, 76, 34.4, 31.6, "graphite"),
    ])
    ends = [group([drum("z", (x, y - 3, 0), 2.9, (5.6, 22.4), "graphite", "bright", sides=14), box(x - .5, y - 3, 5, x + .5, y - .4, 5.6, "cyan")], spin("z", (x, y - 3, 0), 1.4)) for x in (6, 70)]
    cross = [group([drum("x", (0, 29, z), 2.4, (33, 49), "graphite", "bright", sides=12), box(33.4, 28.6, z - 2.6, 48.6, 29.4, z - 2, "brass")], spin("x", (0, 29, z), 1.1)) for z in (5, 26)]
    under = [box(34, 26, 5, 48, 26.8, 26, "belt")]
    cleats = [group([box(34, 25, 5, 48, 26, 6, "steel")], slide((0, 0, 1), curve(1.6, [(0, 0), (1.6, 20)], phase=.4 * k)), when=RUN) for k in range(4)]
    copper = falling((10, 26, 12), [(0, 0, 0, 0), (.4, 1, -6.6, 0), (4, 60, -6.6, 0), (4.6, 66, -13, 0)], 7, 4.6, 1.3, "copper")
    iron = falling((10, 26, 16), [(0, 0, 0, 0), (.4, 1, -6.4, 0), (2.1, 29, -6.4, 0), (2.4, 32, -2, 0), (3.6, 32, -2, 11), (4.1, 32, -12, 12)], 6, 4.1, 1.5, "steel")
    return rig((5, 3, 2), still, ends, cross, group(under), cleats, copper, iron, lamp(8, 40, 13))


def scrap_shear():
    """A crocodile shear bites old plate into pieces, worked by a crank and flywheel. 4 x 2 x 2."""
    beat, pivot = 2.4, (38, 14, 0)
    bite = curve(beat, [(0, -20), (.9, 0), (1.1, 0), (beat, -20)], ease=True)
    fixed, moving = engine(57, 7, rod=beat / 2)
    still = group([
        box(0, 0, 0, 64, 2.4, 32, "cast_rivet"), box(0, 2.4, 0, 64, 3, 1, "hazard"), box(14, 2.4, 10, 46, 10, 20, "green_rivet"), box(14, 10, 10, 34, 13, 20, "green_rivet"), box(12, 12, 9.4, 32, 14, 11, "bright"), *[box(32, 9, z, 46, 24, z + 2.4, "green_rivet") for z in (8.4, 19.2)], drum("z", (38, 14, 0), 3, (7.4, 22.6), "brass", sides=12),
        # crank bearings
        *[box(49, 2.4, z, 57, 17, z + 2.4, "green_rivet") for z in (17, 27)],
        # feed table and scrap crate
        box(0, 11, 12, 13, 12.6, 30, "steel"), *[box(x, 2.4, z, x + 1.6, 11, z + 1.6, "cast") for x in (1, 10) for z in (13, 27)], box(14, 2.4, 1.4, 34, 3.4, 8.6, "timber"), box(14, 3.4, 1.4, 34, 8, 2.4, "timber"), *[box(x, 3.4, 2.4, x + 1, 8, 8.6, "timber") for x in (14, 33)],
        *[box(15 + 4.2 * n, 3.4, 3, 18.6 + 4.2 * n, 6 + n % 2, 7.6, t, turn=("y", 17 * n - 20, (17 + 4.2 * n, 4, 5))) for n, t in enumerate(("steel", "copper", "red", "bright"))], *fixed,
    ])
    jaw = group([box(12, 14, 12, 50, 21, 18, "red", turn=("z", 0, pivot)), box(13, 13.2, 11.4, 32, 15, 13, "bright"), box(8, 15.4, 12.6, 13, 20, 17.4, "red"), box(36, 19, 11, 44, 24, 19, "red"), drum("z", (47, 17.5, 0), 2, (11, 20), "brass", sides=10)], swing("z", pivot, bite))
    crank = (53, 14, 0)
    fly = group([*wheel("z", crank, 13, (22.4, 26), "red", "brass", 6, hub=2.8, thick=3, sides=22), drum("z", crank, 1.8, (15, 31), "steel", sides=10), drum("z", crank, 4.6, (14, 17), "cast", sides=14), drum("z", (55.6, 14, 0), 1.2, (12, 15), "brass", sides=8)], spin("z", crank, beat))
    plate = group([box(1, 14, 13, 22, 14.8, 28, "steel"), box(2, 14.8, 16, 6, 15.2, 25, "red")], slide((0, 0, -1), curve(beat * 3, [(0, 0), (1.1, 0), (2, 3.4), (3.5, 3.4), (4.4, 6.8), (5.9, 6.8), (6.4, 6.8), (7.2, 0)])), swell((1, 14, 20), curve(beat * 3, [(0, 1), (6.2, 1), (6.4, 0), (6.7, 0), (7.2, 1)])), when=RUN)
    cut = falling((22, 14, 10), [(0, 0, 0, 0), (1, 0, 0, 0), (1.5, 1, -8, -4), (beat, 1, -8, -5)], 1, beat, 2, "steel")
    return rig((4, 2, 2), still, jaw, fly, plate, cut, moving, lamp(3, 12.6, 28.6))


def shredder():
    """Two hooked shafts turn against each other and tear whatever falls in. 4 x 3 x 2."""
    y, turn, shafts = 27, 3.0, (11, 21)
    still = group([
        box(0, 0, 0, 64, 2.4, 32, "graphite"), box(0, 2.4, 0, 64, 3, 1, "hazard"), *[box(x, 2.4, z, x + 3.4, 20, z + 3.4, "gray") for x in (2, 38) for z in (3, 25.6)], box(2, 18, 2, 42, 20, 30, "gray"),
        *[box(x, 20, 2, x + 3, 34, 30, "green_rivet") for x in (2, 39)], *[box(5, 20, z, 39, 26, z + 1.6, "green_rivet") for z in (2, 28.4)],
        # hopper, cut low in front so the shafts can be seen
        box(4, 34, 27, 40, 47, 28.6, "white", turn=("x", 12, (0, 34, 28))), *[box(x, 34, 3, x + 1.6, 46, 29, "white") for x in (2.6, 39.8)], box(4, 31, 2, 40, 36, 3.4, "white"), box(4, 33, 1.6, 40, 34.2, 2.1, "cyan", glow=True),
        # drives
        *[drum("x", (0, y, z), 4.6, (44, 59), "vent", "green", sides=16) for z in shafts], *[drum("x", (0, y, z), 5, (x, x + 1.6), "green", sides=16) for z in shafts for x in (43, 58)], box(44, 2.4, 5, 60, 21, 27, "gray"), box(43, 21, 5, 60, 22.6, 27, "graphite"),
        box(50, 33, 11, 62, 47, 21, "white"), box(51, 36, 10.5, 61, 45, 11.1, "screen", glow=True), box(52, 22.6, 14, 56, 33, 18, "gray"),
        # outfeed belt to the front
        box(8, 8, 1, 36, 9.4, 28, "belt"), *[box(x, 6, 1, x + 1.6, 11, 28, "gray") for x in (6.4, 36)], *[drum("x", (0, 7.2, z), 1.8, (8, 36), "bright", sides=10) for z in (3, 27)], *[box(x, 2.4, z, x + 1.6, 6, z + 2, "gray") for x in (6.4, 36) for z in (4, 22)],
    ])
    rows = []
    for n, z in enumerate(shafts):
        at, side = (0, y, z), 1 if n else -1
        disc = [drum("x", at, 2.6, (3, 44), "bright", sides=10)]
        for k in range(8):
            x = 6 + 4 * k + 2 * n
            disc += [drum("x", at, 4.8, (x, x + 2), "steel", "cast", sides=14), *[box(x, y + 3.6, z - .2, x + 2, y + 6.4, z + 2 * side + .2 if side > 0 else z + .4, "bright", turn=("x", 120 * j + 25 * k, at)) if side > 0 else box(x, y + 3.6, z - 2, x + 2, y + 6.4, z + .4, "bright", turn=("x", 120 * j - 25 * k, at)) for j in range(3)]]
        rows.append(group(disc, spin("x", at, -side * turn)))
    junk = []
    for n, (x, t, w, h) in enumerate(((12, "red", 4, 3), (22, "copper", 3, 4), (32, "steel", 4, 2.4), (17, "white", 3, 3), (28, "brass", 2.6, 3.4))):
        c, phase = (x, 38, 16), 4.0 * n / 5
        junk.append(group([box(x - w, 38 - h, 16 - w * .8, x + w, 38 + h, 16 + w * .8, t, turn=("z", 24 * n - 40, c))], swell(c, curve(4, [(0, 0), (.3, 1), (2, 1), (3.8, .1), (4, 0)], phase=phase)), slide((0, -1, 0), curve(4, [(0, -8), (.8, 3), (4, 13)], phase=phase)), when=RUN))
    chips = [g for k, (x, t) in enumerate(((12, "steel"), (19, "copper"), (26, "red"), (32, "brass"))) for g in falling((x, 19, 18), [(0, 0, 0, 0), (.4, 0, -8.4, 0), (1.8, 0, -8.4, -16), (2.1, 0, -14, -17.4)], 3, 2.1, 1.1, t)]
    return rig((4, 3, 2), still, rows, junk, chips, lamp(47, 32, 22))


RIGS = {f.__name__: f for f in (magnet_drum, belt_separator, scrap_shear, shredder)}
BLOCKS = {"separator_t3": "magnet_drum", "separator_t4": "belt_separator", "recycler_t3": "scrap_shear", "recycler_t4": "shredder"}
