"""Washing, mixing and spinning machines of the steam and electric ages, several blocks each."""
from pack_rig_kit import box, curve, drum, gear, group, lamp, puffs, rig, shown, slide, spin, swell, swing, wheel
from pack_rigs_yard import drops

RUN = ["run"]
AT_WORK = ["run", "idle"]


def engine(x, z, y=3, rod=1.0):
    """A small upright steam engine: red cylinder, brass bands, crosshead rod and exhaust pipe."""
    still = [box(x - 5, y, z - 5, x + 5, y + 3, z + 5, "cast"), drum("y", (x, 0, z), 4, (y + 3, y + 15), "red", "cast", sides=14), *[drum("y", (x, 0, z), 4.5, (a, a + 1.4), "brass", sides=14) for a in (y + 3, y + 13.6)],
             drum("y", (x + 4.6, 0, z + 3), 1, (y + 3, y + 26), "copper", sides=8), drum("y", (x + 4.6, 0, z + 3), 1.6, (y + 25, y + 27), "brass", sides=8)]
    move = group([drum("y", (x, 0, z), 1.1, (y + 12, y + 20), "bright", sides=8), box(x - 2, y + 19, z - 2, x + 2, y + 21, z + 2, "brass")], slide((0, 1, 0), curve(rod, [(0, 0), (rod / 2, 4), (rod, 0)], ease=True)))
    return still, [move, *puffs((x + 4.6, y + 28, z + 3), 14, 5, 2.6, 2, "puff", (3, 1))]


def falling(start, points, count, period, size, tex):
    """Lumps that run through `points`, a list of (time, dx, dy, dz) counted from `start`."""
    x, y, z = start
    out = []
    for n in range(count):
        s, phase = size * (.8 + .4 * (n % 3) / 2), period * n / count
        line = [slide(d, curve(period, [(t, p[i]) for t, *p in points], phase=phase)) for i, d in enumerate(((1, 0, 0), (0, 1, 0), (0, 0, 1)))]
        out.append(group([box(x - s, y - s, z - s, x + s, y + s, z + s, tex, turn=("y", 31 * n, start))], swell(start, curve(period, [(0, 0), (period * .06, 1), (period * .94, 1), (period, 0)], phase=phase)), *line, when=RUN))
    return out


def trommel():
    """A long sieve drum rolls over a trough while pipes hose the ore clean. 4 x 3 x 2."""
    turn, at = 4.0, (0, 26, 13)
    fixed, moving = engine(55, 25)
    still = group([
        box(0, 0, 0, 64, 3, 32, "cast_rivet"), box(0, 3, 0, 64, 3.6, 1, "hazard"), box(8, 3, 2, 48, 6, 24, "steel_rivet"), *[box(8, 6, z, 48, 11, z + 1.4, "steel_rivet") for z in (2, 22.6)], *[box(x, 6, 2, x + 1.4, 11, 24, "steel_rivet") for x in (8, 46.6)], box(9.4, 6, 3.4, 46.6, 9, 22.6, "slurry"),
        *[box(x, 3, z, x + 3, 17, z + 3, "green_rivet") for x in (9, 43) for z in (2, 21)], *[box(x, 15, 2, x + 3, 18, 24, "green_rivet") for x in (9, 43)],
        # feed chute
        box(0, 3, 9, 5, 28, 17, "green_rivet"), box(0, 28, 6, 11, 30, 20, "steel_rivet", turn=("z", -14, (0, 28, 0))), *[box(0, 30, z, 11, 36, z + 1.4, "steel_rivet", turn=("z", -14, (0, 28, 0))) for z in (6, 18.6)],
        # water main
        drum("y", (30, 0, 28.6), 1.6, (3, 43), "copper", sides=10), drum("z", (30, 42, 0), 1.4, (13, 29), "copper", sides=10), drum("x", (0, 42, 13), 1.4, (12, 46), "copper", sides=10), *[drum("y", (x, 0, 13), 1.8, (39.4, 42), "brass", sides=8) for x in (16, 25, 34, 43)], drum("z", (30, 24, 0), 2.6, (26, 27.4), "red", hollow=1.8, sides=12),
        # clean ore chute at the east end
        box(48, 13, 5, 60, 14.4, 21, "bright", turn=("z", -18, (48, 14, 0))), box(52, 3, 6, 63, 9, 17, "timber"), box(53, 8.6, 7, 62, 9.4, 16, "ore"),
        box(43, 3, 24, 51, 8, 30, "cast"), *fixed,
    ])
    sieve = [*[drum("x", at, 11.4, (x, x + 2), "steel", hollow=9.8, sides=20) for x in (9, 21, 33, 46)], *[box(10, 26 + 10.2, 12.2, 47, 26 + 11.2, 13.8, "vent", turn=("x", 18 * k, at)) for k in range(20)], *gear("x", at, 11.4, (42, 44.4), "brass", 26, 1.4)[1:], drum("x", at, 11.6, (42, 44.4), "brass", hollow=10, sides=20)]
    lifts = [box(11, 16.2, 12.4, 46, 18.4, 13.6, "steel", turn=("x", 60 * k, at)) for k in range(6)]
    pinion = group([*gear("x", (0, 13.6, 23.6), 2.2, (42, 44.4), "steel", 7, 1.2), drum("x", (0, 13.6, 23.6), 1, (41, 52), "bright", sides=8)], spin("x", (0, 13.6, 23.6), -turn / 5))
    ore = falling((4, 33, 13), [(0, 0, 3, 0), (.5, 7, -3, 0), (3.4, 42, -13, 0), (3.9, 52, -21, 0), (4.2, 53, -22, 0)], 8, 4.2, 1.8, "ore")
    return rig((4, 3, 2), still, group(sieve + lifts, spin("x", at, turn)), pinion, moving, ore, *[drops((x, 39, 13), 20, 5, .9, .6) for x in (16, 25, 34, 43)], *[drops((x, 15, 12), 6, 3, .8, .6, "slurry") for x in (18, 28, 38)], lamp(5, 36, 24))


def flotation_bank():
    """Three stirred tanks: metal clings to the froth, paddles skim it into the launder. 5 x 3 x 2."""
    tanks = (13, 38, 63)
    still = [
        box(0, 0, 0, 80, 3, 32, "graphite"), box(0, 3, 8, 77, 5, 31, "gray"), *[box(0, 5, z, 77, 24, z + 1.6, "white") for z in (8, 29.4)], *[box(x, 5, 9.6, x + 1.8, 24, 29.4, "white") for x in (0, 25, 50, 75.2)], box(0, 12, 7.5, 77, 13.4, 8.1, "cyan", glow=True), box(1.6, 5, 9.6, 75.4, 21, 29.4, "slurry"), box(1.6, 21, 9.6, 75.4, 22.4, 29.4, "froth"),
        # launder along the front
        box(0, 12.6, 2, 77, 14, 8, "gray"), box(0, 14, 2, 77, 18, 3.2, "gray"), *[box(x, 14, 3.2, x + 1.2, 18, 8, "gray") for x in (0, 75.8)], box(1.2, 14, 3.2, 75.8, 15.4, 8, "froth"), *[box(x, 3, 3, x + 2.4, 12.6, 7, "graphite") for x in (6, 37, 68)], drum("y", (76, 0, 5), 2, (3, 12.6), "bright", sides=10),
        # bridge with the drives
        box(0, 30, 16, 80, 32.4, 25, "gray"), *[box(x, 3, 30, x + 3, 33, 32, "gray") for x in (0, 77)], *[box(x, 30, 24, x + 3, 32.4, 32, "gray") for x in (0, 77)],
        *[drum("y", (x, 0, 20.5), 5, (32.4, 43), "vent", "green", sides=16) for x in tanks], *[drum("y", (x, 0, 20.5), 5.4, (a, a + 1.4), "green", sides=16) for x in tanks for a in (32.4, 42)], *[box(x + 4, 34, 18, x + 8, 40, 23, "green") for x in tanks],
        # feed pipe and panel
        drum("y", (77.6, 0, 26), 2, (3, 28), "bright", sides=10), drum("x", (0, 26, 26), 2, (70, 78), "bright", sides=10), box(22, 32.4, 22, 29, 46, 25, "graphite"), box(22.8, 36, 21.5, 28.2, 44, 22.1, "screen", glow=True),
    ]
    moving = []
    for n, x in enumerate(tanks):
        at = (x, 0, 20.5)
        moving.append(group([drum("y", at, 1.1, (8, 33), "bright", sides=8), drum("y", at, 2.6, (22, 24.6), "graphite", sides=12), *[box(x, 23, 19.7, x + 7, 24, 21.3, "cyan", turn=("y", 120 * k, at)) for k in range(3)]], spin("y", at, 1.1)))
        paddle = (0, 24.4, 10)
        moving.append(group([drum("x", paddle, .9, (x - 11, x + 11), "bright", sides=8), *[box(x - 10, 24.4, 9.6, x + 10, 28.6, 10.4, "red", turn=("x", 90 * k, paddle)) for k in range(4)]], spin("x", paddle, -3.2 - .3 * n)))
        for k in range(6):
            c = (x - 8 + 3.2 * k, 22, 12.4 + k * 5 % 14)
            moving.append(group([box(c[0] - 1.4, 21, c[2] - 1.4, c[0] + 1.4, 23.6, c[2] + 1.4, "froth", turn=("y", 40 * k, c))], swell(c, curve(1.8, [(0, .3), (1.2, 1), (1.7, 1.1), (1.8, .3)], phase=.3 * k)), when=RUN))
    foam = [f for x in tanks for f in falling((x - 6, 22, 8.6), [(0, 0, 0, 0), (.4, 0, -1, -2), (1, 0, -6, -3), (1.4, 0, -6, -3)], 3, 1.4, 1.4, "froth") + falling((x + 5, 22, 8.6), [(0, 0, 0, 0), (.4, 0, -1, -2), (1, 0, -6, -3), (1.4, 0, -6, -3)], 2, 1.4, 1.2, "froth")]
    return rig((5, 3, 2), group(still), moving, foam, lamp(4, 32.4, 20))


def edge_runner():
    """Two heavy stone wheels roll round a pan and knead what is in it. 3 x 2 x 2."""
    turn, at = 4.0, (17, 0, 16)
    fixed, moving = engine(41, 24)
    still = group([
        box(0, 0, 0, 48, 2.4, 32, "cast_rivet"), box(34, 2.4, 0, 48, 3, 1, "hazard"), drum("y", at, 13, (2.4, 6), "stone", sides=20), drum("y", at, 15.2, (6, 7), "green_rivet", sides=24), drum("y", at, 15.6, (6, 10), "green_rivet", "brass", hollow=14.4, sides=24), drum("y", at, 14.4, (7, 8), "slurry", "canvas", sides=24),
        *[box(x, 2.4, 14, x + 2, 29, 18, "green") for x in (0, 32.4)], box(0, 28, 13.4, 36, 31, 18.6, "green_rivet"), drum("y", at, 2.6, (27, 32), "brass", sides=12), box(34, 2.4, 3, 46, 12, 13, "timber"), box(35, 11.6, 4, 45, 12.6, 12, "copper"), *fixed,
    ])
    post = [drum("y", at, 1.6, (8, 28), "bright", sides=10), drum("y", at, 2.8, (13, 19), "brass", sides=12), drum("x", (0, 16, 16), 1.1, (6.6, 27.4), "steel", sides=8), *[box(17 + 4, 8, 16, 17 + 13, 11, 17, "cast", turn=("y", d, at)) for d in (60, 240)], *gear("y", at, 6, (23, 25), "brass", 16, 1.2)]
    wheels = [group([drum("x", (0, 15.4, 16), 7.2, (x, x + 5), "stone", "ceramic", sides=18), drum("x", (0, 15.4, 16), 7.5, (x + 1.8, x + 3.2), "steel", sides=18), drum("x", (0, 15.4, 16), 2, (x - .5, x + 5.5), "brass", sides=8), box(x - .3, 17, 15.2, x + 5.3, 21.6, 16.8, "graphite")], spin("x", (0, 15.4, 16), side * turn * .7), spin("y", at, turn)) for x, side in ((5, 1), (24, -1))]
    small = (29, 0, 16)
    drive = group([*gear("y", (26, 0, 16), 1.9, (23, 25), "steel", 6, 1), drum("y", (26, 0, 16), .8, (22, 28), "bright", sides=8)], spin("y", (26, 0, 16), -turn / 3.4))
    dust = puffs((small[0] - 12, 9, 6), 6, 4, 2.4, 1, "puff", (0, -2))
    return rig((3, 2, 2), still, group(post, spin("y", at, turn)), wheels, drive, moving, dust, lamp(4, 31, 16))


def v_blender():
    """A steel V tumbles end over end, splitting and joining the powder at every turn. 4 x 3 x 2."""
    turn, at, y = 3.6, (0, 25, 16), 25
    still = group([
        box(0, 0, 0, 64, 2.4, 32, "graphite"), box(0, 2.4, 0, 64, 3, 1, "hazard"), box(0, 2.4, 6, 11, 40, 28, "white"), box(0, 40, 6, 11, 42, 28, "graphite"), box(53, 2.4, 6, 64, 40, 28, "white"), box(53, 40, 6, 64, 42, 28, "graphite"), *[box(x, 9, 5.5, x + 11, 10.4, 6.1, "cyan", glow=True) for x in (0, 53)],
        box(1.6, 24, 5.4, 9.4, 36, 6.1, "screen", glow=True), box(54.6, 14, 5.4, 62.4, 34, 6.1, "vent"), *[drum("x", at, 5, (x, x + 2), "gray", sides=16) for x in (10.6, 51.4)],
        # guard rail in front and discharge drum
        *[box(x, 2.4, 1.4, x + 1.4, 16, 2.8, "brass") for x in (12, 31.3, 50.6)], *[box(12, h, 1.6, 52, h + 1.2, 2.6, "brass") for h in (9, 15)], drum("y", (32, 0, 18), 5, (2.4, 7), "cyan", "canvas", sides=16),
    ])
    arm = lambda side: [drum("y", (32, y - 10, 16), 7.4, (y - 10, y + 13), "steel", "steel", sides=20, turn=("z", side * 38, (32, y - 10, 16))), drum("y", (32, y - 10, 16), 7.9, (y + 9, y + 11), "bright", sides=20, turn=("z", side * 38, (32, y - 10, 16))), drum("y", (32, y - 10, 16), 5, (y + 13, y + 14.4), "graphite", "red", sides=16, turn=("z", side * 38, (32, y - 10, 16)))]
    vee = group([*arm(1), *arm(-1), drum("y", (32, 0, 16), 4, (y - 15.4, y - 10), "bright", "graphite", sides=14), drum("x", at, 2.4, (11, 53), "bright", sides=12), *[box(x, y - 3.6, 12.4, x + 3, y + 3.6, 19.6, "steel_rivet") for x in (14, 47)]], spin("x", at, turn))
    return rig((4, 3, 2), still, vee, lamp(5, 42, 17))


def hung_centrifuge():
    """A basket hung from a beam spins sugar-white crystals dry; a steam engine drives it by belt. 3 x 3 x 2."""
    turn, at = .8, (16, 0, 16)
    fixed, moving = engine(41, 24, rod=.8)
    still = group([
        box(0, 0, 0, 48, 2.4, 32, "cast_rivet"), box(34, 2.4, 0, 48, 3, 1, "hazard"), *[box(16 - 1.6, 2.4, 25, 16 + 1.6, 7, 29, "cast", turn=("y", 90 * k + 45, at)) for k in range(4)], drum("y", at, 13.6, (6, 24), "green_rivet", hollow=12.2, sides=24), drum("y", at, 12.4, (6, 7.4), "cast", sides=24), *[drum("y", at, 14, (a, a + 1.4), "brass", hollow=12.2, sides=24) for a in (7, 23)],
        *[box(x, 2.4, 27.6, x + 3, 44, 31, "cast_rivet") for x in (3, 26)], box(3, 41, 13, 6, 44, 31, "cast_rivet"), box(26, 41, 13, 29, 44, 31, "cast_rivet"), box(3, 41, 13, 29, 45, 19, "green_rivet"), drum("y", at, 3.6, (39, 47), "brass", sides=14),
        box(13, 7, 0, 19, 8, 4, "bright", turn=("x", -14, (0, 8, 4))), box(12, 2.4, .4, 20, 5, 6, "timber"), box(35, 2.4, 4, 47, 9, 15, "timber"), box(36, 8.6, 5, 46, 10, 14, "ingot"), *fixed,
    ])
    basket = group([drum("y", at, 11, (9, 22.6), "vent", "bright", hollow=10, sides=24), drum("y", at, 10.1, (10, 21), "ceramic", "froth", hollow=6.4, sides=24), drum("y", at, 10.4, (8.4, 9.4), "steel", sides=24), drum("y", at, 1.3, (9, 40), "bright", sides=10), drum("y", at, 3, (9.4, 13), "brass", sides=12), *[box(16, 13, 15, 26, 14.4, 17, "brass", turn=("y", 120 * k, at)) for k in range(3)], drum("y", at, 5, (33, 36), "red", sides=16), box(12, 36, 15.2, 20, 36.8, 16.8, "brass")], spin("y", at, turn))
    pulley = (37, 0, 21)
    drive = group([drum("y", pulley, 3, (33, 36), "red", sides=14), drum("y", pulley, 1, (26, 38), "steel", sides=8), box(34.6, 36, 20.4, 39.4, 36.6, 21.6, "brass")], spin("y", pulley, turn * .6))
    belt = group([box(16, 33.8, z, 38, 35.2, z + .6, "leather", turn=("y", -13.4, (16, 34, 16))) for z in (11.6, 19.6)] + [box(30, 26, 20, 44, 28, 22, "cast")])
    return rig((3, 3, 2), still, basket, drive, belt, moving, drops((16, 6, 1), 2.6, 4, .5, .8, "slurry"), lamp(4.6, 45, 22))


def decanter():
    """A long bowl with a screw inside spins mud into liquid at one end and cake at the other. 5 x 2 x 2."""
    turn, at = .9, (0, 17, 15)
    still = group([
        box(0, 0, 0, 80, 2.4, 32, "graphite"), box(0, 2.4, 0, 80, 3, 1, "hazard"), box(2, 2.4, 6, 60, 8, 24, "gray"), box(2, 6, 5.5, 60, 7.2, 6.1, "cyan", glow=True), *[box(x, 8, 7, x + 6, 20, 23, "green") for x in (3, 52)], *[drum("x", at, 6, (x, x + 6), "green", "green_rivet", sides=18) for x in (3, 52)],
        # the back half of the hood and its hinges
        box(12, 8, 24, 50, 27, 26, "white"), box(12, 27, 16, 50, 29, 26, "white"), *[box(x, 8, 14, x + 1.6, 27, 24, "white") for x in (10.6, 49.8)],
        # motor and gearbox
        box(60, 2.4, 7, 78, 7, 25, "gray"), drum("x", (0, 13, 16), 6, (62, 77), "vent", "green", sides=18), *[drum("x", (0, 13, 16), 6.4, (x, x + 1.6), "green", sides=18) for x in (61.4, 76)], box(58, 8, 9, 61, 26, 22, "hazard"),
        # feed pipe in, liquid and cake out
        drum("x", at, 1.8, (0, 4), "bright", sides=10), drum("y", (1.8, 0, 15), 1.8, (3, 17), "bright", sides=10), box(14, 2.4, .6, 24, 3.4, 6, "steel"), box(38, 2.4, 1, 49, 7, 6, "steel_rivet"), box(39, 6.6, 1.6, 48, 7.6, 5.6, "slurry"),
        box(62, 19, 10, 76, 32, 24, "white"), box(63, 22, 9.5, 75, 30.6, 10.1, "screen", glow=True),
    ])
    bowl = [drum("x", at, 7.6, (12, 34), "bright", "steel", sides=22), *[drum("x", at, 7.6 - .9 * k, (34 + 2.6 * k, 36.6 + 2.6 * k), "bright", sides=22) for k in range(5)], *[drum("x", at, 8, (x, x + 1), "steel", sides=22) for x in (12, 22, 33)], drum("x", at, 2.6, (9, 58), "steel", sides=12)]
    bowl += [box(14 + 2.4 * k, 24.2, 14, 16.4 + 2.4 * k, 25, 16, "cyan", turn=("x", 45 * k + 180 * s, at)) for k in range(8) for s in range(2)]
    cake = falling((44, 13, 8), [(0, 0, 0, 0), (.6, 0, -5, -4), (.8, 0, -5.4, -4)], 4, .8, 1.1, "slurry")
    return rig((5, 2, 2), still, group(bowl, spin("x", at, turn)), cake, *[drops((x, 9, 4.6), 5, 3, .5, .7) for x in (17, 21)], lamp(6.6, 23, 15))


RIGS = {f.__name__: f for f in (trommel, flotation_bank, edge_runner, v_blender, hung_centrifuge, decanter)}
BLOCKS = {
    "washer_t3": "trommel", "washer_t4": "flotation_bank", "mixer_t3": "edge_runner", "mixer_t4": "v_blender",
    "centrifuge_t3": "hung_centrifuge", "centrifuge_t4": "decanter",
}
