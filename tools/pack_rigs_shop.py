"""Shop machines of the steam and electric ages, several blocks each: crushers, wire blocks, formers and
the turning centre."""
from pack_rig_kit import box, curve, drum, gear, group, lamp, puffs, rig, shown, slide, sparks, spin, swell, swing, wheel

RUN = ["run"]
AT_WORK = ["run", "idle"]


def jaw_crusher():
    """A heavy jaw chews rock between two flywheels. 3 x 3 x 2."""
    turn, shaft, pivot = 1.6, (33, 35), (27, 40, 0)
    still = group([
        box(0, 0, 0, 48, 3, 32, "cast_rivet"), box(0, 3, 0, 48, 3.6, 1, "hazard"),
        box(8, 3, 24, 38, 34, 27, "green_rivet"), box(8, 3, 5, 12, 34, 8, "green_rivet"), box(33, 3, 5, 38, 34, 8, "green_rivet"), box(24, 3, 5, 33, 9, 8, "green_rivet"), box(12, 30, 5, 33, 34, 8, "green_rivet"), *[box(6, 34, z - .4, 40, 36, z + 3.4, "cast") for z in (5, 24)], *[box(29, 32, z - .8, 37, 39, z + 3.8, "brass") for z in (5, 24)],
        box(8, 3, 8, 11, 34, 24, "cast_rivet"), *[box(11, 8, z, 13, 34, z + 1.6, "steel", turn=("z", -8, (11, 8, 0))) for z in (8.6, 11.8, 15, 18.2, 21.4)],
        # hopper
        box(4, 36, 5, 6, 46, 27, "steel_rivet", turn=("z", 16, (6, 36, 0))), box(8, 36, 5, 26, 44, 6.4, "steel_rivet", turn=("x", -14, (0, 36, 6))), box(8, 36, 25.6, 26, 44, 27, "steel_rivet", turn=("x", 14, (0, 36, 26))),
        # discharge chute to the front
        box(12, 4, 0, 24, 5, 12, "bright", turn=("x", -16, (0, 5, 12))), box(11, 3, 0, 12, 7, 5, "cast"), box(24, 3, 0, 25, 7, 5, "cast"),
        # engine
        box(38.4, 3, 9, 47.4, 7, 23, "cast"), drum("y", (43, 0, 18), 4, (7, 19), "red", "cast", sides=14), *[drum("y", (43, 0, 18), 4.5, (y, y + 1.4), "brass", sides=14) for y in (7, 17.6)], drum("y", (43, 0, 18), 1.4, (19, 23), "bright", sides=8),
        drum("y", (43, 0, 27), 1.4, (3, 30), "copper", sides=8), drum("z", (43, 13, 0), 1.2, (21, 27), "copper", sides=8), drum("y", (43, 0, 27), 1.9, (29, 31), "brass", sides=8),
    ])
    chew = swing("z", pivot, curve(turn, [(0, -3), (turn / 2, 3), (turn, -3)], ease=True))
    jaw = group([box(23, 9, 8.6, 28, 40, 23.4, "cast_rivet", turn=("z", -8, (27, 40, 0))), *[box(21.4, 10, z, 23, 38, z + 1.6, "steel", turn=("z", -8, (27, 40, 0))) for z in (9.8, 13, 16.2, 19.4)]], chew)
    wheels = []
    for a in (.6, 28.2):
        wheels += wheel("z", (*shaft, 0), 11, (a, a + 3.2), "red", "brass", 6, hub=2.6, thick=2.6, sides=20)
    wheels.append(drum("z", (*shaft, 0), 1.8, (0, 32), "steel", sides=10))
    rocks = []
    for n, (x, z, s) in enumerate(((16, 12, 2.6), (19, 18, 2.2), (15, 21, 2), (18, 14, 2.4))):
        c, phase = (x, 40, z), turn * 2 * n / 4
        rocks.append(group([box(x - s, 40 - s, z - s, x + s, 40 + s, z + s, "ore", turn=("y", 31 * n, c))], swell(c, curve(turn * 2, [(0, .3), (.4, 1), (1.6, .9), (2.9, .35), (3.1, 0), (turn * 2, 0)], phase=phase)),
                           slide((0, -1, 0), curve(turn * 2, [(0, -3), (.8, 6), (turn * 2, 32)], phase=phase)), when=RUN))
    grit = [group([box(13 + 2.4 * n, 5, 9, 14.4 + 2.4 * n, 6.4, 10.4, "ore")], slide((0, -.28, -1), curve(1, [(0, 0), (1, 9)], phase=n * .37 % 1)), swell((14 + 2.4 * n, 5, 4), curve(1, [(0, 1), (.9, 1), (1, .2)], phase=n * .37 % 1)), when=RUN) for n in range(5)]
    return rig((3, 3, 2), still, jaw, group(wheels, spin("z", (*shaft, 0), turn)), rocks, grit, puffs((43, 32, 27), 14, 5, turn * 2, 2, "puff", (3, 0)), puffs((18, 10, 6), 6, 3, 2, 1.4, "puff", (0, -3)), lamp(3, 3, 28))


def ball_mill():
    """A riveted drum turns on its trunnions, driven by a ring gear. 4 x 3 x 2."""
    turn, at = 4.0, (0, 25, 16)
    bolts = [box(x, 25 + 12.6, 15, x + 2, 25 + 14, 17, "bright", turn=("x", 30 * k, at)) for x in (18, 27, 36) for k in range(12)]
    shell = group([drum("x", at, 13, (15, 43), "steel_rivet", sides=20), *[drum("x", at, 13.6, (x, x + 1.4), "steel", sides=20) for x in (15, 23, 32, 41.6)], *bolts, drum("x", at, 9, (12, 15), "cast_rivet", sides=16), drum("x", at, 9, (43, 47), "cast_rivet", sides=16),
                   drum("x", at, 4.4, (6, 12), "bright", sides=12), drum("x", at, 4.4, (47, 53), "bright", sides=12), *gear("x", at, 14, (38, 41), "brass", 24, 1.6)], spin("x", at, turn))
    still = group([
        box(0, 0, 0, 64, 2.4, 32, "cast"), box(0, 2.4, 0, 64, 3, 1, "hazard"), *[box(x, 2.4, 9, x + 4, 25, 23, "green_rivet") for x in (7, 48)], *[box(x - .5, 25, 10, x + 4.5, 31, 22, "green") for x in (7, 48)],
        # feed box and hopper
        box(0, 18, 11, 6, 32, 21, "gray"), box(0, 32, 9, 8, 33, 23, "steel_rivet"), *[box(x, 33, 9, x + 1, 43, 23, "steel_rivet") for x in (0, 7)], *[box(1, 33, z, 7, 43, z + 1, "steel_rivet") for z in (9, 22)], box(0, 2.4, 13, 5, 18, 19, "gray"),
        # motor behind the drum, pinion under the gear
        box(44, 2.4, 25, 62, 5, 31.6, "cast_rivet"), drum("x", (0, 9.6, 27.6), 4, (46, 61), "vent", "cast_rivet", sides=14), box(50, 13, 26, 57, 16, 30, "green"),
        # discharge and panel
        box(53, 14, 11, 62, 22, 21, "gray"), box(55, 3, 6, 61, 14, 14, "bright"), box(54, 22, 12, 63, 40, 22, "gray"), box(55.4, 28, 11.6, 61.6, 37, 12.1, "screen", glow=True), box(56, 24, 11.7, 61, 26.4, 12.1, "vent"),
    ])
    pinion = group([*gear("x", (0, 9.6, 27.6), 3, (37.6, 41.4), "steel", 8, 1.2), drum("x", (0, 9.6, 27.6), 1.2, (34, 46), "bright", sides=8)], spin("x", (0, 9.6, 27.6), -turn / 4))
    rocks = [group([box(2.4, 41, 12 + 3 * n, 5.2, 43.8, 14.8 + 3 * n, "ore")], slide((0, -1, 0), curve(1.8, [(0, -2), (1.8, 9)], phase=.6 * n)), swell((4, 34, 14 + 3 * n), curve(1.8, [(0, 0), (.3, 1), (1.6, 1), (1.8, 0)], phase=.6 * n)), when=RUN) for n in range(3)]
    dust = [group([box(56.6 + n, 13, 8, 57.8 + n, 14.2, 9.2, "ore")], slide((0, -1, -.4), curve(.8, [(0, 0), (.8, 9)], phase=.27 * n)), when=RUN) for n in range(3)]
    return rig((4, 3, 2), still, shell, pinion, rocks, dust, lamp(59, 40, 17))


def turning_centre():
    """A closed lathe with its door open: the turret brings up one tool after another. 4 x 3 x 2."""
    axis, beat, hub = (0, 24, 15), 8.0, (0, 30, 24)
    still = group([
        box(0, 0, 2, 64, 3, 32, "graphite"), box(0, 3, 2, 64, 13, 32, "white"), box(0, 13, 28, 64, 40, 32, "white"), box(0, 13, 2, 12, 40, 28, "white"), box(52, 13, 2, 64, 40, 28, "white"), box(0, 40, 2, 64, 44, 32, "gray"), box(12, 38.6, 6, 52, 40, 8, "light", glow=True),
        box(12, 13, 3, 52, 14, 28, "steel"), box(12, 14, 20, 52, 17, 23, "bright"), box(12, 34, 26, 52, 36, 28, "bright"), box(0, 8, 1.6, 64, 9, 2.2, "cyan", glow=True), box(12, 13, 1.4, 52, 15, 3, "gray"),
        # sliding door parked on the left, panel on the right
        box(1, 14, 1, 12, 39, 2, "gray"), box(2.4, 20, .6, 10.6, 36, 1.1, "soot"), box(10.4, 22, .2, 11.2, 30, 1, "bright"), box(53.4, 24, 1, 63, 37, 2.2, "graphite"), box(54.2, 27, .6, 62.2, 36, 1.1, "screen", glow=True), box(54.2, 24.8, .6, 62.2, 26.4, 1.1, "board"),
        drum("x", axis, 7, (12, 14), "gray", sides=16), box(44, 17, 11, 50, 28, 19, "gray"), drum("x", axis, 1.6, (40, 44), "bright", sides=8), box(40, 44, 20, 56, 47, 30, "vent"),
    ])
    chuck = group([drum("x", axis, 6.4, (14, 19), "steel", sides=16), *[box(19, 26, 14, 21, 29.4, 16, "bright", turn=("x", 120 * k, axis)) for k in range(3)]], spin("x", axis, .5))
    work = group([drum("x", axis, 2.8, (19, 40), "bright", sides=14), drum("x", axis, 3.8, (23, 27), "copper", sides=14), drum("x", axis, 3.4, (31, 34), "steel", sides=14), box(21, 26.6, 14.4, 39, 27.2, 15.6, "steel")], spin("x", axis, .5), when=AT_WORK)
    feed = slide((1, 0, 0), curve(beat, [(0, 0), (3, 14), (3.4, 14), (4.4, 0), (7, 9), (7.4, 9), (beat, 0)]))
    step = swing("x", hub, curve(beat, [(0, 0), (3.4, 0), (4.4, 90), (7.4, 90), (beat, 180)], ease=True))
    turret = group([drum("x", hub, 5, (20, 25), "graphite", sides=8), *[box(21.4, 34, 23, 23.6, 38, 25, "bright", turn=("x", 90 * k + 45, hub)) for k in range(4)]], step, feed)
    slide_ = group([box(18, 17, 21, 27, 28, 27, "gray")], feed)
    spray = [group([box(21.6, 27, 17, 22.4, 27.8, 17.8, "cyan", glow=True)], slide((.3 * (k - 2), -1, -.5), curve(.5, [(0, 0), (.5, 9)], phase=.1 * k)), feed, when=RUN) for k in range(5)]
    return rig((4, 3, 2), still, chuck, work, slide_, turret, spray, lamp(6, 44, 10))


def bull_block():
    """A steam-turned drum drags rod through the die and piles up wire. 3 x 2 x 2."""
    turn, at, coil = 3.0, (33, 0, 16), (9, 0, 13)
    still = group([
        box(0, 0, 0, 48, 2.4, 32, "cast_rivet"), box(0, 2.4, 0, 48, 3, 1, "hazard"), drum("y", at, 10, (2.4, 9), "green_rivet", sides=20), drum("y", coil, 4, (2.4, 8), "cast", sides=12),
        box(17.6, 2.4, 1.6, 21.6, 11, 9, "green"), box(17, 11, 1.6, 22.2, 17, 8.6, "brass"), drum("x", (0, 14, 5), 1.8, (16, 23), "bright", "graphite", sides=10),
        # engine along the back
        box(1, 2.4, 23, 22, 8, 31, "cast"), drum("x", (0, 12, 27), 4, (2, 14), "red", "cast", sides=14), *[drum("x", (0, 12, 27), 4.5, (x, x + 1.2), "brass", sides=14) for x in (2, 12.8)], box(4, 15.6, 25, 11, 18, 29, "brass"),
        drum("y", (7, 0, 27), 1.2, (18, 29), "copper", sides=8), drum("y", (7, 0, 27), 1.8, (28, 30), "brass", sides=8), box(24, 2.4, 25, 26, 14, 29, "cast"),
    ])
    rod = group([drum("x", (0, 12, 27), 1, (14, 24), "bright", sides=8)], slide((1, 0, 0), curve(turn / 3, [(0, 0), (turn / 6, 4), (turn / 3, 0)], ease=True)))
    drag = group([drum("y", at, 11.6, (9, 10.6), "cast", sides=20), drum("y", at, 10.4, (10.6, 23), "steel", sides=20), drum("y", at, 11.2, (12, 18), "coil_across", "copper", sides=20), drum("y", at, 11.6, (23, 24.4), "red", sides=20),
                  *[box(33 - .8, 24.4, 16, 33 + .8, 25.6, 26.6, "brass", turn=("y", 90 * k, at)) for k in range(4)], drum("y", at, 2.4, (24.4, 28), "brass", sides=10)], spin("y", at, turn))
    pay = group([drum("y", coil, 7.6, (8, 9), "timber", sides=16), drum("y", coil, 7.8, (9, 17), "coil_across", "copper", hollow=5, sides=16), *[box(9 + 4, 9, 12.4, 9 + 5, 20, 13.6, "steel", turn=("y", 90 * k, coil)) for k in range(4)]], spin("y", coil, turn * 1.6))
    wire = group([drum("x", (0, 14, 5.1), .8, (9, 16.4), "copper", sides=8), drum("x", (0, 14, 5.1), .45, (22.6, 33), "bright", sides=8)], when=AT_WORK)
    return rig((3, 2, 2), still, rod, drag, pay, wire, puffs((7, 30, 27), 16, 5, 3, 2, "puff", (4, 0)), lamp(45, 2.4, 28))


def multi_block():
    """Four motor-driven blocks in a row, each pulling the wire thinner and faster. 5 x 2 x 2."""
    y, top, blocks = 15, 22.4, ((25, 6.6, 2.4), (39, 6.6, 1.8), (53, 6.6, 1.3))
    face = lambda x, r, tex: [drum("z", (x, y, 0), r + .8, (4, 5), "gray", sides=18), drum("z", (x, y, 0), r, (5, 12), tex, "steel", sides=18), drum("z", (x, y, 0), r + .8, (12, 13), "gray", sides=18), drum("z", (x, y, 0), 1.6, (3, 14), "bright", sides=8),
                              *[box(x - .7, y, 3.6, x + .7, y + r, 4.1, "cyan", turn=("z", 120 * k, (x, y, 0))) for k in range(3)]]
    still = group([box(0, 0, 0, 80, 2.4, 32, "graphite"), box(0, 2.4, 14, 80, 24, 31, "gray"), box(0, 24, 13, 80, 26, 32, "white"), box(0, 5, 13.6, 80, 6, 14.1, "cyan", glow=True), box(0, 2.4, 1, 80, 5, 14, "graphite"),
                   *[box(x - 5, 26, 18, x + 5, 30, 28, "vent") for x in (25, 39, 53)], *[box(x - 1.6, 5, 5, x + 1.6, 20, 12, "green") for x in (32, 46, 61)], *[box(x - 2, 20, 5.6, x + 2, 24.6, 11.4, "brass") for x in (17, 32, 46, 61)], box(15.4, 5, 5, 18.6, 20, 12, "green"),
                   box(3, 13, 13.6, 13, 21, 14.1, "screen", glow=True)])
    moving = [group(face(x, r, "coil_across"), spin("z", (x, y, 0), -t)) for x, r, t in blocks]
    moving += [group(face(8, 6.6, "copper"), spin("z", (8, y, 0), -3.6)), group(face(71, 6.6, "bright"), spin("z", (71, y, 0), -1))]
    wire = group([drum("x", (0, top - .7, 8.5), r, (a, b), t, sides=6) for r, a, b, t in ((.8, 8, 17, "copper"), (.65, 17, 32, "copper"), (.5, 32, 46, "copper"), (.38, 46, 61, "bright"), (.26, 61, 71, "bright"))], when=AT_WORK)
    return rig((5, 2, 2), still, moving, wire, lamp(76, 26, 22))


def cam_press():
    """A flywheel press punches gears from a strip of red-hot steel. 3 x 3 x 2."""
    beat, hub, z = 2.0, (0, 36, 15), 13
    still = group([
        box(0, 0, 0, 48, 3, 32, "cast_rivet"), box(0, 3, 0, 48, 3.6, 1, "hazard"), *[box(x, 3, 6, x + 7, 40, 24, "green_rivet") for x in (8, 33)], box(8, 40, 5, 40, 46, 25, "green"), box(7, 38.6, 4.6, 41, 40, 25.4, "brass"),
        box(15, 3, 6, 33, 11, 21, "cast"), box(16, 11, 6, 32, 13, 20, "bright"), *[box(x, 14, 9, x + 1.6, 38, 17, "bright") for x in (15, 31.4)], drum("z", (24, 43, 0), 2.6, (4, 5), "brass", "gauge", sides=12),
        # engine on the right
        box(41, 3, 10, 47.6, 8, 26, "cast"), drum("y", (44, 0, 20), 3.2, (8, 22), "red", "cast", sides=12), drum("y", (44, 0, 20), 3.7, (20.6, 22), "brass", sides=12), drum("y", (44, 0, 27), 1.2, (3, 40), "copper", sides=8), drum("z", (44, 15, 0), 1, (23, 27), "copper", sides=8),
        # bin for the finished gears
        box(17, 3, .4, 31, 4, 6, "steel_rivet"), box(17, 4, .4, 31, 8, 1.4, "steel_rivet"), *[box(x, 4, .4, x + 1, 8, 6, "steel_rivet") for x in (17, 30)], *[drum("y", (20 + 4 * k, 0, 3.6), 1.7, (4, 5 + k % 2), "dull", sides=8) for k in range(3)],
    ])
    turn = spin("x", hub, beat)
    fly = group([*wheel("x", hub, 12, (1.6, 5), "red", "brass", 6, hub=2.6, thick=2.6, sides=20), drum("x", hub, 1.8, (0, 34), "steel", sides=10), drum("x", (0, 37.6, 15), 3.6, (19, 29), "brass", sides=14)], turn)
    drop = slide((0, -1, 0), curve(beat, [(0, 0), (.5, 3), (1, 9.4), (1.5, 3), (beat, 0)], ease=True))
    ram = group([box(17, 24, 8, 31, 32, 18, "cast_rivet"), box(16.4, 27, 7.6, 31.6, 29, 18.4, "red"), drum("y", (24, 0, z), 4, (22.4, 24), "bright", sides=12), box(22, 32, 13, 26, 36, 17, "steel")], drop)
    blank = group([drum("y", (24, 0, z), 4, (13, 14.6), "hot", sides=14, glow=True)], shown((24, 13, z), beat, .1, 1), when=RUN)
    made = group(gear("y", (24, 0, z), 3.8, (13, 14.2), "ember", 10, 1.4), slide((0, 0, -1), curve(beat, [(0, 0), (1.4, 0), (1.9, 9), (beat, 9)], ease=True)), shown((24, 13, z), beat, 1, 1.9), when=RUN)
    return rig((3, 3, 2), still, fly, ram, blank, made, sparks((24, 14, 11), beat, 1, 12, count=10, up=5), puffs((44, 41, 27), 8, 4, beat * 2, 2, "puff", (3, 0)), lamp(3, 3, 28))


def roll_former():
    """Strip runs through pairs of rolls that close it into a tube, then a torch seals it. 5 x 2 x 2."""
    line, stands = 15, (15, 28, 41)
    still = [box(0, 0, 0, 80, 2.4, 32, "graphite"), box(0, 2.4, 3, 80, 8, 24, "white"), box(0, 6, 2.6, 80, 7, 3.1, "cyan", glow=True), box(6, 8, 23, 48, 20, 31, "gray"), *[box(x - 4, 11, 22.6, x + 4, 17, 23.1, "vent") for x in stands],
             box(51, 8, 17, 59, 30, 27, "gray"), box(52, 27, 8, 58, 30, 18, "gray"), drum("y", (55, 0, 13), 1.4, (18.6, 27), "copper", sides=8), box(52.4, 19, 16.6, 57.6, 25, 17.1, "screen", glow=True), box(64, 8, 17, 72, 26, 25, "gray")]
    moving = []
    for x in stands:
        for z in (4.4, 18.6):
            still += [box(x - 3.4, 8, z, x - 1.6, 27, z + 3, "green_rivet"), box(x + 1.6, 8, z, x + 3.4, 27, z + 3, "green_rivet"), box(x - 3.4, 27, z, x + 3.4, 29.4, z + 3, "green"), drum("y", (x, 0, z + 1.5), .9, (29.4, 31.4), "bright", sides=8)]
        for side, tex in ((-1, "steel"), (1, "bright")):
            at = (x, line + side * 4.4, 0)
            moving.append(group([drum("z", at, 3.6, (8, 18), tex, "brass", sides=14), drum("z", at, 1.2, (4, 22), "steel", sides=8), box(x - .4, at[1] + 3.2, 8.4, x + .4, at[1] + 3.8, 17.6, "graphite")], spin("z", at, side * 1.4)))
    strip = [box(0, line - .5, 6.6, 15, line + .5, 19.4, "steel")]
    for a, b, half, tall in ((15, 28, 5, 2.4), (28, 41, 3.8, 3.8)):
        strip += [box(a, line - 2, 13 - half, b, line - 1.2, 13 + half, "steel"), box(a, line - 1.6, 13 - half, b, line - 1.6 + tall, 13 - half + .8, "steel"), box(a, line - 1.6, 13 + half - .8, b, line - 1.6 + tall, 13 + half, "steel")]
    strip.append(drum("x", (0, line, 13), 2.8, (41, 66), "steel", "graphite", hollow=2, sides=14))
    beat = 3.0
    cut = group([drum("x", (0, line, 13), 2.8, (66, 78), "bright", "graphite", hollow=2, sides=14)], slide((1, 0, 0), curve(beat, [(0, -8), (2, 0), (beat, 0)])), shown((72, line, 13), beat, 0, 2.7), when=RUN)
    blade = group([drum("x", (0, 24, 13), 4.4, (66.4, 67.2), "bright", "steel", sides=16)], spin("x", (0, 24, 13), .4), slide((0, -1, 0), curve(beat, [(0, 0), (2, 0), (2.3, 5), (2.6, 0), (beat, 0)])), when=RUN)
    parked = group([drum("x", (0, 24, 13), 4.4, (66.4, 67.2), "bright", "steel", sides=16)], when=["idle", "fault"])
    arc = group([drum("y", (55, 0, 13), 1, (17.4, 19), "cyan", sides=6, glow=True)], swell((55, 18, 13), curve(.3, [(0, .7), (.1, 1.2), (.2, .8), (.3, .7)])), when=RUN)
    rest = [box(68, 8, 9, 70, 12, 17, "gray"), box(75, 8, 9, 77, 12, 17, "gray")]
    return rig((5, 2, 2), group(still + rest), moving, group(strip, when=AT_WORK), cut, blade, parked, arc, sparks((55, 17.6, 12), .6, .05, 6, count=6, up=3), lamp(76, 8, 21))


RIGS = {"jaw_crusher": jaw_crusher, "ball_mill": ball_mill, "turning_centre": turning_centre, "bull_block": bull_block,
        "multi_block": multi_block, "cam_press": cam_press, "roll_former": roll_former}
BLOCKS = {
    "crusher_t3": "jaw_crusher", "crusher_t4": "ball_mill", "lathe_t4": "turning_centre", "wire_drawer_t3": "bull_block",
    "wire_drawer_t4": "multi_block", "former_t3": "cam_press", "former_t4": "roll_former",
}
