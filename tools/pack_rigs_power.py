"""One-block power: hand dynamo, water wheels, small engines, jar batteries and the first transformers."""
import math

from pack_rig_kit import box, curve, drum, gear, group, lamp, puffs, rig, slide, spin, swell, swing, wheel

RUN = ["run"]


def pulse(solids, pivot, period, phase=0, low=.3):
    """Solids that breathe in and out while the machine works."""
    return group(solids, swell(pivot, curve(period, [(0, low), (period / 2, 1), (period, low)], ease=True, phase=phase)), when=RUN)


def bushing(x, z, y0, y1, r=1.1, tex="ceramic", tip="copper", step=1.3):
    """A ribbed insulator with a metal cap."""
    ribs = int((y1 - y0 - 1) / step)
    return [drum("y", (x, 0, z), r * .62, (y0, y1 - .8), tex, sides=8), *[drum("y", (x, 0, z), r, (y0 + step * k + .3, y0 + step * k + .3 + step * .45), tex, sides=10) for k in range(ribs)], drum("y", (x, 0, z), r * .6, (y1 - .8, y1), tip, sides=8)]


def strokes(axis, crank, radius, rod, period, phase=0):
    """Curve of a crosshead on the far end of a connecting rod, measured from the crank centre."""
    keys = []
    for i in range(25):
        a = math.tau * (i / 24 + phase)
        keys.append((period * i / 24, radius * math.cos(a) + math.sqrt(rod ** 2 - (radius * math.sin(a)) ** 2) - rod))
    return slide(axis, curve(period, keys))


def hand_dynamo():
    """A crank turns a big brass gear, a pinion spins the coil between two red magnets."""
    slow, fast = 2.4, .8
    still = group([
        box(.6, 0, 1, 15.4, 1.6, 15, "darkwood"), *[box(x, 1.6, 9, x + 1.2, 10.6, 11, "bronze") for x in (2.2, 12.6)], *[box(x, 1.6, 3.2, x + 1.2, 12, 5.4, "timber") for x in (2.2, 12.6)],
        # horseshoe magnet round the armature
        box(4.2, 1.6, 7.4, 6, 12, 13, "red"), box(10, 1.6, 7.4, 11.8, 12, 13, "red"), box(4.2, 12, 7.4, 11.8, 14, 13, "red"), box(4.2, 1.6, 7.4, 6, 3.6, 13, "bright"), box(10, 1.6, 7.4, 11.8, 3.6, 13, "bright"),
        *[drum("y", (x, 0, 13.8), .8, (1.6, 3.8), "copper", sides=8) for x in (6, 10)],
    ])
    big = group([*gear("x", (0, 9.6, 4.3), 4, (13.9, 15), "bronze", teeth=12, tooth=.9), drum("x", (0, 9.6, 4.3), .8, (.4, 15.6), "steel", sides=8), box(.4, 9, 3.7, 1.2, 14.4, 4.9, "steel"), drum("x", (0, 13.8, 4.3), .9, (-2.2, .6), "timber", sides=8)], spin("x", (0, 9.6, 4.3), slow))
    coil = group([drum("x", (0, 7.4, 10), .7, (1.4, 15.2), "steel", sides=8), *gear("x", (0, 7.4, 10), 1.3, (13.9, 15), "bronze", teeth=6, tooth=.7), drum("x", (0, 7.4, 10), 1.9, (6.4, 9.6), "coil_across", sides=6), box(6.6, 4.9, 9.2, 9.4, 9.9, 10.8, "copper")], spin("x", (0, 7.4, 10), -fast))
    glow = pulse([box(7.2, 14, 9.4, 8.8, 15.4, 11, "spark", glow=True)], (8, 14, 10.2), .5)
    return rig((1, 1, 1), still, big, coil, glow)


def _wheel_stand(post, foot, cap, rim, spoke, paddle, blades, housing, period):
    """An undershot wheel between two bearings, paddles dipping, driving a small box of gears."""
    at = (0, 8.6, 8)
    still = group([
        *[box(x, 0, 1.4, x + 2, 1.8, 14.6, foot) for x in (.4, 13.6)], *[box(x + .3, 1.6, z, x + 1.7, 9.4, z + 1.8, post, turn=("x", s * 24, (x, 8.6, 8))) for x in (.4, 13.6) for z, s in ((7.1, 1), (7.1, -1))], *[box(x, 7, 6.4, x + 2, 10.2, 9.6, cap) for x in (.4, 13.6)],
        box(2.4, 0, 1.8, 13.6, 1, 3, foot), box(2.4, 0, 13, 13.6, 1, 14.2, foot), box(13.4, 10.2, 5.6, 15.8, 14.6, 10.4, housing), drum("x", (0, 12.6, 8), 1.2, (15.6, 16), "copper", sides=10),
    ])
    turning = [drum("x", at, 1, (1, 15), "steel", sides=8)]
    for x in (3, 11.6):
        turning += wheel("x", at, 6.6, (x, x + 1.2), rim, spoke, 6, hub=1.7, thick=1.1, sides=18)
    turning += [box(3.2, 14.2, 7.6, 12.6, 16.6, 8.4, paddle, turn=("x", 360 / blades * k, at)) for k in range(blades)]
    drops = [group([box(4 + 2.4 * k, 8, .8, 4.8 + 2.4 * k, 8.8, 1.6, "water")], swell((4.4 + 2.4 * k, 8.4, 1.2), curve(.8, [(0, 0), (.15, 1), (.7, .7), (.8, 0)], phase=.23 * k)), slide((0, -1, -.15), curve(.8, [(0, 0), (.4, 2), (.8, 8)], phase=.23 * k)), when=RUN) for k in range(4)]
    return rig((1, 1, 1), still, group(turning, spin("x", at, period)), drops)


def wooden_wheel():
    return _wheel_stand("timber", "darkwood", "bronze", "timber", "darkwood", "timber", 10, "darkwood", 4.8)


def iron_wheel():
    return _wheel_stand("cast_rivet", "cast", "brass", "red", "cast", "steel_rivet", 12, "green_rivet", 3.2)


def beam_engine():
    """An upright copper boiler rocks a beam; the far end turns a small flywheel."""
    beat, pivot = 2.4, (8, 12.4, 5)
    still = group([
        box(.6, 0, 1, 15.4, 1.6, 15.4, "stone"), box(1.4, 1.6, 7.6, 9, 4.4, 14.8, "brick"), box(3, 2, 7.2, 7.4, 4, 7.7, "ember", glow=True), drum("y", (5.2, 0, 11.2), 3.4, (4.4, 11), "copper", "bronze", sides=14), *[drum("y", (5.2, 0, 11.2), 3.7, (y, y + .7), "bronze", sides=14) for y in (4.6, 9.8)], drum("y", (5.2, 0, 11.2), 2, (11, 12.4), "bronze", sides=12), drum("y", (5.2, 0, 11.2), .9, (12.4, 16), "copper", sides=8),
        drum("y", (3.4, 0, 5), 1.8, (1.6, 7), "bronze", "brass", sides=12), box(3, 6, 6.4, 3.8, 6.8, 8.4, "copper"), *[box(7.2, 1.6, z, 8.8, 13, z + 1, "timber") for z in (3, 6)], box(6.6, 1.6, 2.6, 9.4, 2.8, 7.4, "darkwood"),
        *[box(12, 1.6, z, 14, 6.4, z + 1, "timber") for z in (2.4, 8.6)], box(10, 1.6, 10.6, 15, 8, 15, "darkwood"), drum("z", (12.5, 5, 0), 2.4, (10, 11), "brass", "gauge", sides=12),
    ])
    rock = swing("z", pivot, curve(beat, [(beat * k / 16, 14 * math.sin(math.tau * k / 16)) for k in range(17)]))
    beam = group([box(2.4, 11.6, 4.4, 13.8, 13.2, 5.6, "timber"), box(7, 11.2, 4, 9, 13.6, 6, "bronze"), drum("z", pivot, .8, (2.6, 7.4), "steel", sides=8)], rock)
    lift = lambda s: slide((0, 1, 0), curve(beat, [(beat * k / 16, s * 1.15 * math.sin(math.tau * k / 16)) for k in range(17)]))
    piston = group([drum("y", (3.4, 0, 5), .5, (4, 12.2), "bright", sides=8)], lift(-1))
    link = group([box(12.7, 6.4, 4.6, 13.3, 12.2, 5.4, "steel")], lift(1))
    fly = group([*wheel("z", (13, 5, 0), 3.4, (6.2, 7.8), "bronze", "timber", 6, hub=1, thick=1, sides=16), drum("z", (13, 5, 0), .6, (2.2, 11), "steel", sides=8), box(12.4, 4.4, 4.6, 13.6, 6.8, 5.4, "bronze")], spin("z", (13, 5, 0), beat))
    return rig((1, 1, 1), still, beam, piston, link, fly, puffs((5.2, 16, 11.2), 9, 4, 2.2, 1.1, "smoke"), puffs((1.4, 6.4, 5), 3, 2, 1.2, .7, "puff", (-3, 0)))


def mill_engine():
    """A horizontal iron engine: cylinder, crosshead, crank, spoked flywheel, dynamo behind."""
    turn, hub = 1.6, (12, 6.6)
    still = group([
        box(.4, 0, 1, 15.6, 1.6, 15.6, "cast_rivet"), box(.8, 1.6, 2.6, 6, 4, 7.4, "cast"), drum("x", (0, 6.6, 5), 2.4, (.6, 5.6), "green", "cast", sides=14), *[drum("x", (0, 6.6, 5), 2.8, (x, x + .7), "brass", sides=14) for x in (.4, 5.2)], box(1.8, 8.8, 3.8, 4.6, 10.2, 6.2, "brass"), drum("y", (3.2, 0, 5), .6, (10, 14), "copper", sides=8), drum("z", (3.2, 13.6, 0), .6, (4.4, 11), "copper", sides=8),
        drum("x", (0, 10, 11.8), 3.4, (.8, 8), "cast_rivet", "green_rivet", sides=14), box(1.2, 1.6, 9.2, 7.6, 7.2, 14.6, "brick"), box(1, 2.6, 8.9, 1.8, 5, 9.3, "cast"), box(2.4, 2.8, 8.8, 6.4, 5.6, 9.3, "fire", glow=True), *[box(x, 2.6, 8.6, x + .4, 5.8, 9, "cast") for x in (3.6, 4.8)], drum("y", (2.6, 0, 12.6), 1.1, (12.8, 16), "cast", "soot", sides=10),
        *[box(5.6, y, 4.2, 9.6, y + .5, 5.8, "bright") for y in (5.2, 7.5)], *[box(11.2, 1.6, z, 12.8, 6.8, z + 1, "cast") for z in (2, 8.4)], box(9.4, 1.6, 9.8, 15.4, 3, 15, "cast"), drum("z", (*hub, 0), 3.2, (10.2, 14.6), "coil_across", "cast_rivet", sides=14), *[drum("z", (*hub, 0), 3.6, (z, z + .8), "green", sides=14) for z in (10, 14)], *[drum("y", (x, 0, 12.4), .6, (9.6, 11.6), "ceramic", sides=8) for x in (11, 13)],
    ])
    fly = group([*wheel("z", (*hub, 0), 4.4, (6.8, 8.2), "red", "brass", 6, hub=1.2, thick=1.1, sides=18), drum("z", (*hub, 0), .6, (1.8, 10), "bright", sides=8), box(11.3, 5.9, 3.6, 14.2, 7.3, 4.4, "steel")], spin("z", (*hub, 0), turn))
    slide_x = strokes((-1, 0, 0), hub, 2, 6, turn, .5)
    lean = [(turn * k / 24, math.degrees(math.asin(2 * math.sin(math.tau * k / 24) / 6))) for k in range(25)]
    head = group([box(6.2, 5.8, 4.4, 7.6, 7.4, 5.6, "steel"), drum("x", (0, 6.6, 5), .4, (3.4, 6.4), "bright", sides=8)], slide_x)
    rod = group([box(7, 6.2, 4, 12.6, 7, 4.6, "bright")], swing("z", (7, 6.6, 0), curve(turn, lean)), slide_x)
    return rig((1, 1, 1), still, fly, head, rod, puffs((2.6, 16.2, 12.6), 9, 4, 1.8, 1.1, "smoke"), puffs((.4, 9, 5), 3, 2, .8, .6, "puff", (-3, 0)), lamp(8.6, 1.6, 13.6))


def _cylinders(xs, z, y0, y1, r, tex, fin):
    out = []
    for x in xs:
        out.append(drum("y", (x, 0, z), r * .8, (y0, y1), tex, sides=12))
        out += [drum("y", (x, 0, z), r, (y0 + .3 + .9 * k, y0 + .7 + .9 * k), fin, sides=12) for k in range(int((y1 - y0) / .9))]
        out.append(drum("y", (x, 0, z), .5, (y1, y1 + .9), "ceramic", sides=6))
    return out


def fuel_generator():
    """A coal burner boils a small drum; two pistons shake over a belt-driven dynamo."""
    turn, at, pulley = 1.0, (0, 5, 5), (0, 5, 12)
    still = group([
        box(.4, 0, 1, 15.6, 1.4, 15.6, "cast_rivet"), box(1, 1.4, 2.4, 8.6, 5.6, 7.6, "green_rivet"), *_cylinders((3, 6.6), 5, 5.6, 9.6, 1.6, "cast", "steel"), box(1, 1.4, 8.6, 8.6, 13, 15, "cast_rivet"), box(2, 2.6, 8.2, 7.6, 6.2, 8.7, "fire", glow=True), *[box(2.6 + 1.3 * k, 2.4, 8, 3 + 1.3 * k, 6.4, 8.4, "cast") for k in range(4)], box(.8, 13, 8.4, 8.8, 14, 15.2, "brass"), drum("y", (3, 0, 12.6), 1.3, (14, 16), "cast", "soot", sides=10),
        # fuel hopper
        box(5, 14, 10.6, 8.4, 15.8, 14, "cast"), box(5.4, 15.4, 11, 8, 16, 13.6, "soot"),
        box(9.6, 1.4, 9, 15, 2.6, 15, "cast"), drum("x", pulley, 2.6, (9.8, 13), "coil", "green", sides=14), *[drum("x", pulley, 2.9, (x, x + .6), "green", sides=14) for x in (9.6, 12.8)], *[drum("y", (x, 0, 12), .5, (7.6, 9.4), "ceramic", sides=8) for x in (10.6, 12.2)], box(9.6, 1.4, 1.6, 12.6, 8.6, 4, "green_rivet"), drum("z", (11.1, 6.6, 0), 1.1, (1.2, 1.6), "gauge", sides=12),
    ])
    wheels = [group([*wheel("x", (0, 5, z), r, (13.6, 14.8), "red", "brass", 4, hub=.9, thick=.8, sides=16), drum("x", (0, 5, z), .6, (8, 14.8), "bright", sides=8)], spin("x", (0, 5, z), p)) for z, r, p in ((5, 3.2, turn), (12, 1.9, turn * .6))]
    belt = group([box(13.9, 8, 5, 14.5, 8.3, 12, "leather", turn=("x", 10.5, (0, 8.1, 5))), box(13.9, 1.7, 5, 14.5, 2, 12, "leather", turn=("x", -10.5, (0, 1.9, 5)))])
    caps = [group([box(x - .7, 9.6, 4.3, x + .7, 11.4, 5.7, "brass")], slide((0, 1, 0), curve(turn, [(0, 0), (turn / 2, 1.1), (turn, 0)], ease=True, phase=p))) for x, p in ((3, 0), (6.6, turn / 2))]
    return rig((1, 1, 1), still, wheels, belt, caps, puffs((3, 16.2, 12.6), 9, 4, 1.5, 1.1, "smoke"), lamp(11, 8.6, 2.8))


def _gas_set(body, trim, tank, pots, turn):
    """A row of finned cylinders on a skid with a fan in front, a gas bottle and an exhaust."""
    n = len(pots)
    still = group([
        box(.4, 0, 1, 15.6, 1.2, 15.6, "cast_rivet"), box(2.6, 1.2, 4, 10.4, 6, 14.4, body), box(3.2, 6, 4.6, 9.8, 7, 13.8, trim), *[s for z in pots for s in _cylinders((6.5,), z, 7, 11, 1.6, "cast", "bright")],
        box(3.6, 8, 5, 4.4, 8.8, 13.6, "copper"), *[box(4.2, 8, z - .3, 5.4, 8.8, z + .3, "copper") for z in pots], box(8.6, 8.4, 5, 9.8, 9.6, 14.6, "dull"), drum("y", (9.2, 0, 14), .9, (9.4, 15.6), "steel", "soot", sides=8), drum("y", (9.2, 0, 14), 1.4, (11, 14), "steel_rivet", sides=10),
        drum("y", (13.2, 0, 12), 2, (1.2, 10), tank, sides=14), drum("y", (13.2, 0, 12), 1.4, (10, 10.8), tank, sides=12), drum("y", (13.2, 0, 12), .6, (10.8, 12), "brass", sides=8), box(4, 11.2, 11.7, 13.4, 11.8, 12.3, "copper"), box(3.7, 8.6, 11.7, 4.3, 11.8, 12.3, "copper"),
        box(11.4, 1.2, 2.4, 15.2, 9, 7.6, body), drum("z", (13.3, 6.8, 0), 1.3, (2, 2.5), "gauge", sides=12), box(12, 2.4, 2.1, 14.6, 4.4, 2.5, "vent"), *[drum("y", (x, 0, 5), .6, (9, 11.2), "ceramic", sides=8) for x in (12.4, 14.2)],
        *[box(x, 1.2, 1.6, x + .8, 9.4, 2.8, trim) for x in (2.2, 10)], box(2.2, 9.4, 1.6, 10.8, 10.2, 2.8, trim),
    ])
    fan = group([drum("z", (6.5, 5.4, 0), .9, (1.4, 4), "brass", sides=8), *[box(6.5, 4.7, 2.2, 10, 6.1, 2.6, "bright", turn=("z", 60 * k, (6.5, 5.4, 0))) for k in range(6)]], spin("z", (6.5, 5.4, 0), turn * .7))
    caps = [group([box(5.6, 11.9, z - .8, 7.4, 13, z + .8, "brass")], slide((0, 1, 0), curve(turn, [(0, 0), (turn / 2, .8), (turn, 0)], ease=True, phase=turn * k / n))) for k, z in enumerate(pots)]
    fire = [group([box(4.6, 9.3, z - .5, 5.1, 10.3, z + .5, "cyan", glow=True)], swell((4.8, 9.8, z), curve(turn, [(0, 1.2), (turn * .3, 0), (turn * .9, 0), (turn, 1.2)], phase=turn * k / n)), when=RUN) for k, z in enumerate(pots)]
    return rig((1, 1, 1), still, fan, caps, fire, puffs((9.2, 16, 14), 7, 4, 1.2, .8, "puff"), lamp(3, 6, 14))


def gas_twin():
    return _gas_set("green_rivet", "brass", "red", (6.6, 11.4), .8)


def gas_triple():
    return _gas_set("steel_rivet", "red", "bright", (6, 9.2, 12.4), .6)


def jar_bank():
    """An iron rack of glass accumulator jars; the plates bubble and glow as they charge."""
    still = [box(.4, 0, 2, 15.6, 1.4, 14.6, "cast_rivet"), *[box(x, 1.4, z, x + 1.2, 16, z + 1.2, "green_rivet") for x in (.6, 14.2) for z in (2.4, 13)], box(.6, 7.6, 2.4, 15.4, 8.6, 14.2, "timber"), box(.4, 15, 2, 15.6, 16, 14.6, "cast_rivet"), box(1.6, 1.4, 13.2, 14.4, 15, 14, "darkwood")]
    glows = []
    for row, y in enumerate((1.4, 8.6)):
        for k in range(4):
            x = 2.2 + 3 * k
            still += [box(x, y, 4, x + 2.6, y + .5, 11.4, "ceramic"), box(x + .2, y + .5, 4.2, x + 2.4, y + 3.6, 11.2, "water"), *[box(x + .5 + .7 * n, y + .5, 3.8, x + .8 + .7 * n, y + 4.6, 11, "copper" if n % 2 else "bright") for n in range(3)], box(x, y + 4.4, 4, x + 2.6, y + 4.9, 11.4, "graphite"), box(x + .9, y + 4.9, 5, x + 1.7, y + 5.6, 5.8, "red" if k % 2 else "copper"), *([box(x + 1.2, y + 5.3, 5.2, x + 4.4, y + 5.7, 5.6, "copper")] if k < 3 else [])]
            glows.append(pulse([box(x + .4, y + 1, 3.6, x + 2.2, y + 3.2, 4.1, "cyan", glow=True)], (x + 1.3, y + 1, 4), 1.6, .4 * k + .8 * row, .15))
    return rig((1, 1, 1), group(still), glows, lamp(8, 16, 8))


def coil_transformer():
    """Two copper windings on an open iron ring, fat and thin, with a buzzing gap."""
    still = group([
        box(.8, 0, 2, 15.2, 1.4, 14, "darkwood"), *[box(1.4, y, 5, 14.6, y + 2.6, 11, "cast") for y in (1.4, 11)], *[box(x, 4, 5, x + 2.6, 11, 11, "cast") for x in (1.4, 12)], *[box(1.4, y + 1.1, 4.8, 14.6, y + 1.5, 5, "steel") for y in (1.4, 11)],
        drum("y", (2.9, 0, 8), 3, (4.4, 10.6), "coil", "copper", sides=12), drum("y", (13.1, 0, 8), 2.6, (4.4, 10.6), "coil", "copper", sides=12), *[drum("y", (13.1, 0, 8), 2.9, (4.4 + 1.6 * k, 5 + 1.6 * k), "bronze", sides=12) for k in range(4)],
        *[s for x in (4, 12) for s in bushing(x, 8, 13.6, 16.8, .9)], *[box(x, 1.4, 12, x + 1.2, 4, 13.2, "brass") for x in (4, 6, 9, 11)],
    ])
    arc = [group([box(6.6 + 1.1 * k, 7 + k % 2, 7.5, 7.8 + 1.1 * k, 7.6 + k % 2, 8.1, "cyan", glow=True)], swell((7.2 + 1.1 * k, 7.4, 7.8), curve(.8, [(0, 1), (.08, .1), (.2, 1), (.3, 0), (.7, 0), (.8, 1)], phase=.07 * k)), when=RUN) for k in range(3)]
    return rig((1, 1, 1), still, arc, lamp(8, 13.6, 11))


def tank_transformer():
    """An oil-filled iron tank with cooling ribs, three porcelain bushings and an oil sight glass."""
    still = group([
        *[box(x, 0, 2, x + 2, 1.4, 14, "cast") for x in (2, 12)], box(2.4, 1.4, 4, 13.6, 10.4, 12, "green_rivet"), box(1.8, 10.4, 3.4, 14.2, 11.4, 12.6, "cast_rivet"), *[box(3 + 1.5 * k, 2.4, z, 3.6 + 1.5 * k, 9.8, z + 1.6, "green") for k in range(7) for z in (2.4, 12)], *[box(x, 2.4, 4.6 + 1.6 * k, x + 1.4, 9.8, 5.2 + 1.6 * k, "green") for k in range(5) for x in (1, 13.6)],
        *[s for x in (4.4, 8, 11.6) for s in bushing(x, 6, 11.4, 16.4, 1.1)], *[s for x in (5.6, 10.4) for s in bushing(x, 10.2, 11.4, 13.6, .8)],
        drum("x", (0, 14.4, 11.4), 1, (2, 5), "green", "brass", sides=10), box(3.2, 11.4, 11, 3.8, 13.6, 11.8, "cast"), box(6.4, 4.4, 1.9, 9.6, 7.6, 2.5, "brass"), drum("z", (8, 6, 0), 1.2, (1.6, 2), "gauge", sides=12),
    ])
    hum = [pulse([box(x - .5, 16.2, 5.5, x + .5, 17, 6.5, "cyan", glow=True)], (x, 16.6, 6), .9, .3 * k, .1) for k, x in enumerate((4.4, 8, 11.6))]
    return rig((1, 1, 1), still, hum, lamp(12.6, 11.4, 10.6))


RIGS = {f.__name__: f for f in (hand_dynamo, wooden_wheel, iron_wheel, beam_engine, mill_engine, fuel_generator, gas_twin, gas_triple, jar_bank, coil_transformer, tank_transformer)}
BLOCKS = {
    "hand_crank_t0": "hand_dynamo", "waterwheel_t0": "wooden_wheel", "waterwheel_t1": "iron_wheel", "steam_engine_t0": "beam_engine", "steam_engine_t1": "mill_engine", "generator_t2": "fuel_generator",
    "gas_generator_t1": "gas_twin", "gas_generator_t2": "gas_triple", "battery_t2": "jar_bank", "transformer_t1": "coil_transformer", "transformer_t2": "tank_transformer",
}
