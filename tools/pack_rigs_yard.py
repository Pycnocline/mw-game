"""One-block washing, mixing, spinning and salvage machines of the bronze and iron ages."""
from pack_rig_kit import box, curve, drum, gear, group, lamp, puffs, rig, shown, slide, spin, swell, swing, wheel

RUN = ["run"]
AT_WORK = ["run", "idle"]


def drops(at, fall, count, period, size=.5, tex="water", drift=(0, 0)):
    """Drops that leave `at` one after another and fall `fall`."""
    x, y, z = at
    return [group([box(x - size, y - size, z - size, x + size, y + size, z + size, tex)], slide((drift[0] / fall, -1, drift[1] / fall), curve(period, [(0, 0), (period * .5, fall * .3), (period, fall)], phase=period * n / count)), when=RUN) for n in range(count)]


def wash_cradle():
    """A wooden rocker box: tip it to and fro and water carries the mud off the ore."""
    beat, pivot = 1.8, (8, 2, 8)
    rock = swing("z", pivot, curve(beat, [(0, -8), (beat / 2, 8), (beat, -8)], ease=True))
    still = group([
        box(1, 0, 2, 15, 1, 14, "darkwood"), *[box(4, 1, z, 12, 2, z + 1.4, "timber") for z in (3, 11.6)],
        # water butt on a post at the back
        *[box(x, 1, 13.4, x + 1.4, 11, 15, "timber") for x in (3, 11.6)], box(2, 11, 9.4, 14, 11.8, 15.6, "darkwood"), drum("y", (8, 0, 12.6), 2.9, (11.8, 15.4), "timber", "water", sides=12), *[drum("y", (8, 0, 12.6), 3.1, (y, y + .6), "bronze", hollow=2.7, sides=12) for y in (12.4, 14.2)],
        box(7.3, 12.2, 8.2, 8.7, 13.2, 10, "bronze"),
    ])
    box_ = group([
        *[drum("z", (8, 6.6, 0), 5, (z, z + 1.2), "timber", sides=12) for z in (3, 11.8)], box(3, 4, 1.4, 13, 4.8, 13, "timber"), *[box(x, 4.8, 1.4, x + 1, 8, 13, "timber") for x in (3, 12)], box(4, 4.8, 12, 12, 8, 13, "timber"),
        box(4, 4.8, 1.6, 12, 5.6, 12, "slurry"), *[box(4, 5.6, z, 12, 6.1, z + .7, "darkwood") for z in (2.4, 4.2, 6)],
        # sieve tray
        *[box(x, 8, 6.4, x + .8, 10.4, 12.8, "darkwood") for x in (3.4, 11.8)], *[box(4.2, 8, z, 11.8, 10.4, z + .8, "darkwood") for z in (6.4, 12)], box(4.2, 8, 7.2, 11.8, 8.6, 12, "bronze"),
        *[box(x, 8.6, z, x + 1.7, 10.2, z + 1.7, "ore", turn=("y", 27 * n, (x + .8, 9, z + .8))) for n, (x, z) in enumerate(((4.8, 7.8), (7.4, 9.6), (9.6, 7.6), (5.4, 10), (9.4, 10.2)))],
        box(13, 5, 7.4, 13.8, 13.6, 8.6, "darkwood"), drum("z", (13.4, 13.6, 0), .7, (6, 10), "bronze", sides=8),
    ], rock)
    return rig((1, 1, 1), still, box_, drops((8, 12, 8.4), 3.4, 4, .7), drops((6, 4.4, 1), 3.6, 3, .8, .45, "slurry"), drops((10, 4.4, 1), 3.6, 3, .9, .45, "slurry"), lamp(3.2, 11.8, 14))


def log_washer():
    """Paddles on an iron shaft stir ore up a flooded trough."""
    turn, at = 2.4, (0, 8.6, 7)
    still = group([
        *[box(x, 0, 2, x + 1.6, 6, 12, "cast_rivet") for x in (1.4, 13)], box(.4, 4.6, 1.6, 15.6, 5.8, 12.4, "green_rivet"), box(.4, 5.8, 1.6, 15.6, 9.4, 2.8, "green_rivet"), box(.4, 5.8, 11.2, 15.6, 10.4, 12.4, "green_rivet"), *[box(x, 5.8, 2.8, x + 1.2, 10.6, 11.2, "green_rivet") for x in (.4, 14.4)],
        box(1.6, 5.8, 2.8, 14.4, 8, 11.2, "water"), *[box(x, 9.4, 5.6, x + 1.4, 11, 8.4, "brass") for x in (.3, 14.3)],
        box(12.4, 4, .2, 14.8, 5, 2, "bright", turn=("x", -20, (13, 5, 2))),
        # spray pipe over the trough
        drum("y", (2.4, 0, 13.4), .7, (0, 13.4), "copper", sides=8), drum("x", (0, 13.4, 13.4), .7, (1.8, 13), "copper", sides=8), *[drum("z", (x, 13.4, 0), .5, (9.6, 13.4), "copper", sides=8) for x in (4, 8, 12)], *[box(x - .8, 12.6, 9, x + .8, 13.8, 10, "brass") for x in (4, 8, 12)],
    ])
    blades = [drum("x", at, 1, (.4, 15.6), "steel", sides=8)]
    for n in range(7):
        blades += [box(2.6 + 1.6 * n, 8.6, 6.2, 3.6 + 1.6 * n, 12, 7.8, "cast", turn=("x", 50 * n + 180 * k, at)) for k in range(2)]
    fly = wheel("x", at, 4, (-.2, .9), "red", "brass", 4, thick=1.1, sides=14)
    lumps = [group([box(-.9, 7.3, 5.6 + n, .9, 9.1, 7.4 + n, "ore", turn=("y", 35 * n, (0, 8, 6.5 + n)))], swell((0, 8.2, 6.5 + n), curve(4.8, [(0, 0), (.4, 1), (4.4, 1), (4.8, 0)], phase=1.6 * n)), slide((1, 0, 0), curve(4.8, [(0, 3), (4.8, 13)], phase=1.6 * n)), when=RUN) for n in range(3)]
    return rig((1, 1, 1), still, group(blades + fly, spin("x", at, turn)), lumps, *[drops((x, 12.2, 9.4), 4, 3, .6, .35) for x in (4, 8, 12)], lamp(13.6, 10.4, 11.8))


def scrap_baler():
    """A screw squeezes scrap in an iron box; a tidy bale slides out at the front."""
    beat = 5.0
    press = slide((0, -1, 0), curve(beat, [(0, 0), (1.6, 3.6), (2.2, 3.6), (3.2, 0), (beat, 0)], ease=True))
    still = group([
        box(.6, 0, .6, 15.4, 1.6, 15.4, "cast_rivet"), box(1.4, 1.6, 4, 3, 9, 14, "green_rivet"), box(13, 1.6, 4, 14.6, 9, 14, "green_rivet"), box(3, 1.6, 12.4, 13, 9, 14, "green_rivet"), box(3, 1.4, .8, 13, 2, 12.4, "bright"),
        *[box(x, 8, 7.4, x + 1.6, 13.6, 10.6, "cast_rivet") for x in (1.2, 13.2)], box(1.2, 12.4, 6.8, 14.8, 14, 11.2, "green"), drum("y", (8, 0, 9), 1.8, (12, 14.4), "brass", sides=10),
        *[box(.6, y, 3.6, 15.4, y + .9, 4.2, "cast_rivet") for y in (8.2,)], box(1.4, 1.6, 3.6, 3, 9, 4.2, "hazard"), box(13, 1.6, 3.6, 14.6, 9, 4.2, "hazard"),
    ])
    screw = group([drum("y", (8, 0, 9), .9, (8, 14.8), "thread", sides=8), *wheel("y", (8, 0, 9), 4.6, (14.4, 15.4), "red", "brass", 4, thick=1, sides=14)], swing("y", (8, 0, 9), curve(beat, [(0, 0), (1.6, 720), (2.2, 720), (3.2, 0), (beat, 0)], ease=True)), press)
    ram = group([box(3.2, 7.4, 5, 12.8, 8.8, 12.2, "steel_rivet")], press)
    bits = [((3.4, 2, 5), (9, 3.2, 7.6), "copper", 12), ((6, 3, 7), (12.4, 4, 10), "steel", -14), ((4, 3.8, 8), (6.4, 6.4, 11.6), "red", 20), ((8, 4, 5), (10.8, 6.4, 7.6), "brass", -9), ((9.2, 2, 8.6), (12.2, 5.8, 11.6), "cast", 6), ((5, 5.4, 5.4), (9, 6.4, 6.6), "bright", 24)]
    loose = group([box(*a, *b, t, turn=("z", d, tuple((p + q) / 2 for p, q in zip(a, b)))) for a, b, t, d in bits], swell((8, 2, 8.5), curve(beat, [(0, 1), (.5, 1), (1.6, .62), (1.65, 0), (4, 0), (4.6, 1), (beat, 1)])), when=RUN)
    bale = [box(4.8, 2, 6, 11.2, 5.2, 11, "steel"), box(4.7, 2.6, 5.9, 11.3, 3.4, 11.1, "copper"), box(4.7, 4.2, 5.9, 11.3, 4.6, 11.1, "red"), *[box(x, 1.95, 5.8, x + .5, 5.3, 11.2, "brass") for x in (6.2, 9.3)]]
    out = group(bale, shown((8, 3.4, 8.5), beat, 1.6, 4.6), slide((0, 0, -1), curve(beat, [(0, 0), (3, 0), (4.4, 5), (beat, 5)], ease=True)), when=RUN)
    waiting = group([box(*a, *b, t, turn=("z", d, tuple((p + q) / 2 for p, q in zip(a, b)))) for a, b, t, d in bits], when=["fault"])
    return rig((1, 1, 1), still, screw, ram, loose, out, waiting, lamp(3, 14, 9))


def mixing_tub():
    """A staved tub with a paddle turned through wooden gears."""
    turn, at = 3.2, (7, 0, 8)
    still = group([
        *[box(x, 0, z, x + 2, 2, z + 2, "darkwood") for x in (2.4, 9.6) for z in (3.4, 10.6)], drum("y", at, 6, (2, 9), "timber", "timber", hollow=5, sides=16), drum("y", at, 5.2, (2, 3), "timber", sides=16), *[drum("y", at, 6.3, (y, y + .8), "bronze", hollow=5.8, sides=16) for y in (3, 7.4)],
        drum("y", at, 5.1, (3, 6.6), "slurry", "canvas", sides=16),
        *[box(6, 2, z, 8, 14, z + 1.2, "darkwood") for z in (.8, 14)], box(5.6, 13, .6, 8.4, 14.2, 15.4, "darkwood"), box(12.6, 0, 6.6, 15, 11.8, 9.4, "darkwood"), box(12, 0, 5.6, 15.6, 1, 10.4, "darkwood"),
    ])
    paddle = group([drum("y", at, .8, (4, 13.2), "bronze", sides=8), *[box(7, 6, 7.4, 11.6, 7.8, 8.6, "darkwood", turn=("y", 90 * k, at)) for k in range(4)], *[box(10.4, 6, 7.2, 11.4, 9.6, 8.8, "timber", turn=("y", 90 * k, at)) for k in range(4)], *gear("y", at, 2.6, (10.6, 11.8), "timber", 10, .9)], spin("y", at, turn))
    crank = group([*gear("x", (0, 11.2 - .2, 8), 1.7, (9.8, 11.2), "timber", 7, .8), drum("x", (0, 11, 8), .7, (9.8, 15.4), "bronze", sides=8), box(15.2, 7.4, 7.5, 15.9, 11.4, 8.5, "bronze")], spin("x", (0, 11, 8), -turn * .7))
    lumps = [group([box(9.2, 6.2, 7.2, 10.8, 7.4, 8.8, t, turn=("y", 120 * k + 60, at))], spin("y", at, turn * 1.6)) for k, t in enumerate(("copper", "ingot", "copper"))]
    return rig((1, 1, 1), still, paddle, crank, *[group(g["solids"], *g["ops"], when=AT_WORK) for g in lumps], lamp(7, 14.2, 2.4))


def tumbler():
    """An iron barrel turns head over heels between two frames and shakes powders together."""
    turn, at = 3.0, (8, 8.6, 8)
    still = group([
        box(.6, 0, 1.6, 15.4, 1.4, 14.4, "cast_rivet"), *[box(x, 1.4, 5.4, x + 1.4, 8, 10.6, "green_rivet") for x in (1, 13.6)], *[box(x, 8, 6.4, x + 1.4, 10.6, 9.6, "green") for x in (1, 13.6)], *[box(x - .1, 10.6, 7, x + 1.5, 11.4, 9, "brass") for x in (1, 13.6)],
        box(4, 1.4, 5, 12, 2, 11, "canvas"),
    ])
    barrel = group([
        drum("y", at, 4.1, (4.4, 12.8), "steel_rivet", sides=14), *[drum("y", at, 4.4, (y, y + .8), "red", sides=14) for y in (4, 8.2, 12.4)], drum("y", at, 2.2, (12.8, 13.8), "brass", sides=10), drum("y", at, 2.2, (3.4, 4.4), "cast", sides=10), box(5.6, 13.8, 7.5, 10.4, 14.3, 8.5, "bright"),
        drum("x", at, 1.1, (.6, 15.4), "bright", sides=8), *gear("x", at, 3, (14.8, 15.8), "brass", 12, .8),
    ], spin("x", at, turn))
    small = (0, 4.2, 10.2)
    pinion = group([*gear("x", small, 1.3, (14.8, 15.8), "steel", 6, .7), drum("x", small, .5, (13, 15.9), "steel", sides=6)], spin("x", small, -turn / 2))
    return rig((1, 1, 1), still, barrel, pinion, puffs((8, 2.4, 5), 3, 3, 2.4, .5, "puff", (0, -2)), lamp(2, 11.4, 8))


def sling_spinner():
    """Four copper buckets on arms fly round a post and settle what is in them."""
    turn, at = 1.4, (8, 0, 9)
    still = group([
        box(1, 0, 2, 15, 1.4, 16, "darkwood"), drum("y", at, 2, (1.4, 5), "timber", "bronze", sides=10), *[box(8 - .7, 1.4, 9, 8 + .7, 4, 13, "timber", turn=("y", 90 * k + 45, at)) for k in range(4)],
        *[box(x, 1.4, 1.4, x + 1.2, 6, 3.6, "darkwood") for x in (5, 9.8)], drum("y", at, 6.9, (1.4, 2), "slurry", hollow=5.6, sides=16),
    ])
    arms = [drum("y", at, .9, (5, 14), "bronze", sides=8), drum("y", at, 1.7, (11.4, 12.4), "brass", sides=10), drum("y", at, 1.2, (14, 15), "brass", sides=8), *gear("y", at, 2.4, (5.4, 6.6), "timber", 9, .8)]
    for k in range(4):
        go = ("y", 90 * k, at)
        arms += [box(8.8, 11.6, 8.5, 13.6, 12.2, 9.5, "timber", turn=go), box(12.4, 7.4, 7.7, 15, 11.4, 10.3, "copper", turn=go), box(12.2, 10.6, 7.5, 15.2, 11.2, 10.5, "brass", turn=go), box(12.9, 11.4, 8.2, 14.5, 11.7, 9.8, "slurry" if k % 2 else "canvas", turn=go)]
    crank = group([*gear("z", (8, 4.2, 0), 1.8, (4, 5.2), "timber", 7, .8), drum("z", (8, 4.2, 0), .6, (.4, 5), "bronze", sides=8), box(7.4, 1, .4, 8.6, 4.8, 1.1, "bronze"), drum("z", (8, 1.4, 0), .5, (-.4, .6), "timber", sides=8)], spin("z", (8, 4.2, 0), turn * .75))
    return rig((1, 1, 1), still, group(arms, spin("y", at, turn)), crank, lamp(2.6, 1.4, 3.6))


def basket_spinner():
    """A sieve basket whirls in an iron tub; the liquid flies out and runs off through the spout."""
    turn, at = .7, (7.4, 0, 7.4)
    still = group([
        *[box(x, 0, z, x + 2, 3, z + 2, "cast_rivet") for x in (1.6, 11.2) for z in (1.6, 11.2)], drum("y", at, 6.8, (3, 11), "green_rivet", "cast_rivet", hollow=5.8, sides=16), drum("y", at, 6, (3, 4), "cast", sides=16), *[drum("y", at, 7, (y, y + .9), "brass", hollow=5.8, sides=16) for y in (3.4, 10.4)],
        box(6.2, 3.6, -.2, 8.6, 4.4, 1.4, "bright"), box(5.6, 3.6, -.2, 6.2, 5.6, 1.4, "bright"), box(8.6, 3.6, -.2, 9.2, 5.6, 1.4, "bright"),
        box(12.6, 0, 12.4, 15.8, 1.4, 15.8, "cast"), drum("y", (14.2, 0, 14.2), .6, (0, 4), "bright", sides=8),
    ])
    basket = group([drum("y", at, 5, (4.6, 10.4), "vent", "bright", hollow=4.4, sides=16), drum("y", at, 4.5, (5, 9.6), "ore", "slurry", hollow=2.4, sides=16), drum("y", at, .8, (.8, 12), "bright", sides=8), drum("y", at, 1.6, (11, 12.4), "brass", sides=8),
                    *[box(7.4, 10, 7, 12.2, 10.6, 7.8, "brass", turn=("y", 120 * k, at)) for k in range(3)], drum("y", at, 2.6, (1.4, 2.6), "red", sides=12)], spin("y", at, turn))
    pulley = group([drum("y", (14.2, 0, 14.2), 1.5, (1.4, 2.6), "red", sides=12), drum("y", (14.2, 0, 14.2), 1.2, (4, 8), "timber", sides=8), box(13.8, 4, 13, 14.6, 5, 15.4, "brass")], spin("y", (14.2, 0, 14.2), turn / 1.6))
    belt = group([box(6.6, 1.7, x, 16.2, 2.3, x + .4, "leather", turn=("y", -45, (7.4, 2, 7.4))) for x in (5.2, 9.2)])
    return rig((1, 1, 1), still, basket, pulley, belt, drops((7.4, 3.6, -.2), 3.2, 4, .6, .4, "slurry"), lamp(2, 11, 12.6))


RIGS = {f.__name__: f for f in (wash_cradle, log_washer, scrap_baler, mixing_tub, tumbler, sling_spinner, basket_spinner)}
BLOCKS = {
    "washer_t1": "wash_cradle", "washer_t2": "log_washer", "recycler_t2": "scrap_baler", "mixer_t1": "mixing_tub", "mixer_t2": "tumbler",
    "centrifuge_t1": "sling_spinner", "centrifuge_t2": "basket_spinner",
}
