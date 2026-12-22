"""One-block furnaces, coolers, cells, casters and stills of the bronze and iron ages."""
from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, shown, slide, spin, swell, swing, wheel

RUN = ["run"]
AT_WORK = ["run", "idle"]


def flames(spots, period=.9, tall=2.4, wide=1.1):
    """Tongues of fire at `spots`, each breathing out of step."""
    out = []
    for n, (x, y, z) in enumerate(spots):
        lick = curve(period, [(0, .55), (period * .4, 1), (period * .7, .75), (period, .55)], phase=period * n * .37 % period)
        out.append(group([box(x - wide, y, z - wide, x + wide, y + tall * .6, z + wide, "fire", glow=True), box(x - wide * .5, y + tall * .6, z - wide * .5, x + wide * .5, y + tall, z + wide * .5, "spark", glow=True)], swell((x, y, z), lick), when=RUN))
    return out


def bubbles(x0, x1, y0, y1, z, count, period=1.4, size=.45, tex="froth"):
    out = []
    for n in range(count):
        x, phase = x0 + (x1 - x0) * ((n * .618) % 1), period * n / count
        out.append(group([box(x - size, y0 - size, z - size, x + size, y0 + size, z + size, tex)], swell((x, y0, z), curve(period, [(0, .3), (period * .8, 1.1), (period, 0)], phase=phase)), slide((0, 1, 0), curve(period, [(0, 0), (period, y1 - y0)], phase=phase)), when=RUN))
    return out


def box_furnace():
    """An iron box furnace: the door lifts, a tray slides in cold and comes out glowing."""
    beat = 6.0
    still = group([
        *[box(x, 0, z, x + 2, 2.4, z + 2, "cast") for x in (1, 13) for z in (3.4, 13)], box(.6, 2.4, 3, 15.4, 4.4, 15.4, "cast_rivet"), box(.6, 4.4, 3, 4, 12, 15.4, "green_rivet"), box(12, 4.4, 3, 15.4, 12, 15.4, "green_rivet"), box(4, 4.4, 13, 12, 12, 15.4, "green_rivet"), box(.6, 10, 3, 15.4, 13, 15.4, "green_rivet"),
        box(4, 4.4, 5, 5, 10, 13, "brick"), box(11, 4.4, 5, 12, 10, 13, "brick"), box(5, 4.4, 12, 11, 10, 13, "brick"), box(5, 4.4, 4, 11, 4.8, 12, "ember", glow=True), box(.3, 12.4, 2.7, 15.7, 13.2, 15.6, "cast_rivet"),
        drum("y", (12, 0, 12.4), 1.7, (13.2, 16), "cast", "soot", sides=10), drum("y", (12, 0, 12.4), 2, (14.6, 15.2), "brass", sides=10), *[box(x, 4.4, 2.2, x + .8, 15.4, 3, "brass") for x in (3.4, 11.8)], box(3.4, 15, 2.2, 12.6, 15.8, 3, "brass"),
        *[box(x, 3.4, -.2, x + .7, 4.2, 5, "cast") for x in (5.4, 9.9)], drum("z", (2.4, 8.4, 0), 1.3, (2.6, 3), "gauge", sides=12),
    ])
    door = group([box(4, 4.6, 2.3, 12, 10, 2.9, "cast_rivet"), box(7, 6.4, 1.8, 9, 7, 2.3, "brass"), box(7.7, 10, 2.4, 8.3, 15.2, 2.8, "steel")], slide((0, 1, 0), curve(beat, [(0, 0), (.6, 0), (1, 5), (2.4, 5), (2.8, 0), (beat, 0)], ease=True)))
    go = slide((0, 0, -1), curve(beat, [(0, 0), (1, 0), (1.5, 6), (2, 6), (2.5, 0), (beat, 0)], ease=True))
    tray = group([box(5.4, 4.8, 6, 10.6, 5.3, 11, "steel")], go)
    bars = lambda t, glow: [box(6 + 1.6 * k, 5.3, 6.6, 7 + 1.6 * k, 6.4, 10.4, t, glow=glow) for k in range(3)]
    hot = group(bars("hot", True), shown((8, 5.3, 8.5), beat, 0, 1.75), go, when=RUN)
    cold = group(bars("ore", False), shown((8, 5.3, 8.5), beat, 1.75, beat), go, when=RUN)
    return rig((1, 1, 1), still, door, tray, hot, cold, flames([(5.8, 4.8, 11.4), (8, 4.8, 11.6), (10.2, 4.8, 11.4)], tall=4, wide=.7), puffs((12, 16.4, 12.4), 9, 4, 2.6, 1.2, "smoke"), lamp(4, 13.2, 9))


def fan_cooler():
    """A belt-driven fan blows across a copper coil; hot bars on the grate turn dull."""
    at, beat = (8, 9.6, 0), 5.0
    still = group([
        box(.6, 0, 1, 15.4, 1.4, 15.4, "cast_rivet"), *[box(x, 1.4, 8, x + 1.4, 16, 14.6, "green_rivet") for x in (1, 13.6)], box(1, 14.8, 8, 15, 16, 14.6, "green_rivet"), box(1, 1.4, 8, 15, 3.4, 14.6, "green_rivet"),
        drum("z", at, 6, (12.4, 13), "cast", hollow=5, sides=18), *[box(2.4, y, 8.4, 13.6, y + .9, 9.4, "copper") for y in (4.4, 6.6, 8.8, 11, 13.2)], *[box(x, y, 8.4, x + 1, y + 3.1, 9.4, "copper") for x, y in ((2.4, 4.4), (12.6, 6.6), (2.4, 8.8), (12.6, 11))], *[box(x, 3.4, 8.7, x + .3, 14.8, 9.1, "bright") for x in (4.6, 6.6, 8.6, 10.6)],
        *[box(x, 1.4, 1.6, x + 1, 4, 7.4, "cast") for x in (2.4, 12.6)], *[box(2.4, 4, z, 13.6, 4.6, z + .6, "steel") for z in (2, 3.4, 4.8, 6.2)],
    ])
    fan = group([drum("z", at, 1.4, (10.6, 14.8), "brass", sides=10), *[box(8, 9, 11, 12.8, 10.6, 11.5, "bright", turn=("z", 72 * k, at)) for k in range(5)], drum("z", at, 2.2, (14.8, 15.8), "red", sides=12)], spin("z", at, .8))
    bars = []
    for k in range(3):
        x = 4 + 3.2 * k
        bars += [group([box(x, 4.6, 2.2, x + 2, 6, 6.4, t, glow=g)], shown((x + 1, 4.6, 4.3), beat, a, b, phase=1.6 * k), when=w) for t, g, a, b, w in (("hot", True, .3, 1.6, RUN), ("dull", True, 1.6, 3, RUN), ("steel", False, 3, 4.8, RUN))]
    wind = [group([box(3.6 + 2.2 * k, 7 + k * 3 % 5, 7.4, 4 + 2.2 * k, 7.4 + k * 3 % 5, 8.2, "puff")], swell((3.8 + 2.2 * k, 7.2 + k * 3 % 5, 7.8), curve(1, [(0, 0), (.2, 1), (1, 0)], phase=.2 * k)), slide((0, -.2, -1), curve(1, [(0, 0), (1, 7)], phase=.2 * k)), when=RUN) for k in range(5)]
    return rig((1, 1, 1), still, fan, bars, wind, lamp(3, 16, 11))


def jar_cell():
    """Two glazed jars joined by a copper bridge; gas bubbles gather under little bells."""
    still = [
        box(.6, 0, 2, 15.4, 1.6, 14, "darkwood"), *[box(x, 1.6, 11.6, x + 1.4, 15, 13.4, "timber") for x in (.8, 13.8)], box(.8, 14, 11.2, 15.2, 15.4, 13.6, "timber"),
        *[drum("y", (x, 0, 7), 3.2, (1.6, 8.4), "ceramic", hollow=2.6, sides=14) for x in (4.2, 11.8)], *[drum("y", (x, 0, 7), 2.7, (1.6, 7.4), "water", sides=14) for x in (4.2, 11.8)], *[drum("y", (x, 0, 7), 3.4, (y, y + .6), "bronze", hollow=2.6, sides=14) for x in (4.2, 11.8) for y in (2.4, 7.8)],
        *[box(x - .4, 5, 7.8, x + .4, 13, 8.6, "copper") for x in (4.2, 11.8)], box(3.8, 12.6, 7.8, 12.2, 13.4, 8.6, "copper"), box(7.4, 12.8, 8.4, 8.6, 14.4, 11.6, "ceramic"),
        # a stack of plates and pads makes the current
        *[drum("y", (8, 0, 11.4), 1.8, (1.6 + 1.2 * k, 2.2 + 1.2 * k), "copper", sides=10) for k in range(8)], *[drum("y", (8, 0, 11.4), 1.6, (2.2 + 1.2 * k, 2.8 + 1.2 * k), "ingot", sides=10) for k in range(8)],
    ]
    bells = [group([drum("y", (x, 0, 6), 1.5, (7, 10.6), "bronze", "brass", sides=10), drum("y", (x, 0, 6), .5, (10.6, 11.4), "brass", sides=8)], slide((0, 1, 0), curve(5, [(0, 0), (4.4, 1.8), (5, 0)], phase=p, ease=True))) for x, p in ((4.2, 0), (11.8, 2))]
    fizz = [b for x in (4.2, 11.8) for b in bubbles(x - 1.8, x + 1.8, 7.3, 8.6, 5, 4, 1.1, .4)]
    spark = [group([box(7.5, 11.2, 9.2, 8.5, 12.2, 10.2, "cyan", glow=True)], swell((8, 11.7, 9.7), curve(.7, [(0, 1), (.1, .2), (.25, 1.1), (.4, 0), (.7, 1)])), when=RUN)]
    return rig((1, 1, 1), group(still), bells, fizz, spark, lamp(2, 15.4, 12.4))


def plate_cell():
    """An iron vat of hanging plates; a crank dips the rack while the liquid fizzes."""
    dip = slide((0, 1, 0), curve(4, [(0, 0), (2, 1.6), (4, 0)], ease=True))
    still = group([
        *[box(x, 0, z, x + 2, 1.6, z + 2, "cast") for x in (1.2, 12.8) for z in (2.4, 11.8)], box(.8, 1.6, 2, 15.2, 2.8, 14.2, "cast_rivet"), *[box(.8, 2.8, z, 15.2, 9, z + 1, "green_rivet") for z in (2, 13.2)], *[box(x, 2.8, 3, x + 1, 9, 13.2, "green_rivet") for x in (.8, 14.2)], box(1.8, 2.8, 3, 14.2, 7.6, 13.2, "water"),
        box(.5, 8.6, 1.7, 15.5, 9.3, 3.1, "brass"), box(.5, 8.6, 13.1, 15.5, 9.3, 14.5, "brass"), *[box(x, 9, 7, x + 1, 15.4, 9.2, "cast_rivet") for x in (.8, 14.2)], box(.8, 14.6, 7, 15.2, 15.6, 9.2, "cast_rivet"), *[drum("x", (0, 12, z), .7, (.4, 2.4), "ceramic", sides=8) for z in (5, 11)],
        box(6, 3.4, 1.3, 10, 6.4, 2, "cast"), drum("z", (8, 5, 0), 1.3, (1, 1.4), "gauge", sides=12),
    ])
    rack = group([*[box(2.6, 11, z, 13.4, 11.9, z + .8, "copper") for z in (4.4, 11)], *[box(3 + 1.6 * k, 3.6, 4.8, 3.6 + 1.6 * k, 11, 11.4, "copper" if k % 2 else "bright") for k in range(7)], *[box(x, 11.9, 7.7, x + .6, 14.8, 8.5, "steel") for x in (4, 11.4)]], dip)
    fizz = bubbles(2.6, 13.4, 7.4, 9.4, 3.9, 7, 1.0, .45) + bubbles(2.6, 13.4, 7.4, 9.4, 12.2, 5, 1.2, .45)
    glow = [group([box(2 + 5.4 * k, 7.5, 3.2, 3.2 + 5.4 * k, 7.8, 4.4, "cyan", glow=True)], swell((2.6 + 5.4 * k, 7.6, 3.8), curve(1.2, [(0, .3), (.6, 1), (1.2, .3)], phase=.4 * k)), when=RUN) for k in range(3)]
    return rig((1, 1, 1), still, rack, fizz, glow, lamp(3, 15.6, 8))


def tilt_pot():
    """A clay pot over a coal fire tips and pours a bright stream into a channel."""
    beat, pivot = 6.0, (8, 9.4, 7)
    still = group([
        box(.6, 0, 1, 15.4, 1.6, 15.4, "stone"), *[box(x, 1.6, 5, x + 2, 7, 14, "brick") for x in (1.4, 12.6)], box(3.4, 1.6, 12.4, 12.6, 7, 14, "brick"), box(3.4, 1.6, 6, 12.6, 3, 12.4, "ember", glow=True), *[box(x, 7, 7.6, x + 1.4, 11, 10.4, "cast_rivet") for x in (1.6, 13)],
        box(6, 1.6, .4, 10, 3.6, 5, "brick"), box(7, 3.6, .4, 9, 3.8, 5, "soot"), box(6, 3.6, .4, 7, 4.6, 5, "stone"), box(9, 3.6, .4, 10, 4.6, 5, "stone"),
    ])
    tip = swing("x", (8, 9.4, 9), curve(beat, [(0, 0), (2.6, 0), (3.4, -58), (4.8, -58), (5.6, 0), (beat, 0)], ease=True))
    pot = group([drum("y", (8, 0, 9), 3.9, (5.4, 12), "cast_rivet", hollow=3.1, sides=14), drum("y", (8, 0, 9), 3.6, (5, 6), "cast", sides=14), drum("y", (8, 0, 9), 3.2, (6, 11), "hot", sides=14, glow=True), drum("y", (8, 0, 9), 4.2, (11.2, 12.2), "steel", hollow=3.1, sides=14), box(7, 11, 4.2, 9, 12, 6, "steel"), drum("x", (0, 9.4, 9), .9, (.8, 15.4), "brass", sides=8), *wheel("x", (0, 9.4, 9), 3, (14.6, 15.6), "red", "brass", 4, thick=.9, hub=.9, sides=12)], tip)
    pour = [group([box(7.4, 3.8, 3.6, 8.6, 9, 4.6, "fire", glow=True)], shown((8, 3.8, 4), beat, 3.3, 4.8), when=RUN), group([box(7, 3.8, .5, 9, 4.2, 4.8, "hot", glow=True)], shown((8, 3.8, 4.8), beat, 3.5, 5.6), when=RUN)]
    return rig((1, 1, 1), still, pot, pour, flames([(4.4, 3, 7), (11.6, 3, 7), (8, 3, 11), (5, 3, 11), (11, 3, 11)], tall=3, wide=.8), puffs((8, 13, 12), 8, 3, 2.4, 1.1, "smoke"), lamp(2.4, 7, 13))


def mould_box():
    """A hand ladle fills an iron mould, the halves part and a fresh ingot shows."""
    beat = 6.0
    still = group([
        box(.6, 0, 1, 15.4, 1.6, 15.4, "cast_rivet"), box(3, 1.6, 2.4, 13, 3.6, 9.6, "cast"), *[drum("x", (0, 5.4, z), .5, (.8, 15.2), "bright", sides=8) for z in (3, 9)], *[box(x, 1.6, 2.4, x + 1.2, 6.4, 9.6, "green_rivet") for x in (.6, 14.2)],
        box(6.6, 1.6, 11.4, 9.4, 13, 13.4, "green_rivet"), box(5.6, 12, 10.6, 10.4, 13.6, 14, "green"),
    ])
    apart = curve(beat, [(0, 0), (3, 0), (3.6, 3), (5, 3), (5.6, 0), (beat, 0)], ease=True)
    half = lambda s: group([box(8 - 2.8, 3.6, 3, 8, 8, 9, "steel_rivet") if s < 0 else box(8, 3.6, 3, 8 + 2.8, 8, 9, "steel_rivet"), box(8 + s * 1.6 - .9, 8, 5, 8 + s * 1.6 + .9, 8.8, 7, "brass")], slide((s, 0, 0), apart))
    ladle = group([drum("y", (8, 0, 7), 2.2, (10.4, 13), "cast", hollow=1.7, sides=12), drum("y", (8, 0, 7), 1.8, (10.8, 12.4), "hot", sides=12, glow=True), drum("z", (8, 12, 0), .5, (9, 15.6), "steel", sides=8), box(7.4, 12.4, 4.4, 8.6, 13, 5.4, "cast")], swing("x", (8, 12.4, 12), curve(beat, [(0, 0), (.6, 0), (1, -16), (2, -16), (2.6, 0), (beat, 0)], ease=True)))
    stream = group([box(7.6, 8, 4.4, 8.4, 11, 5.2, "fire", glow=True)], shown((8, 8, 4.8), beat, .95, 2.05), when=RUN)
    bar = lambda t, g, a, b: group([box(6.6, 3.8, 4, 9.4, 6.4, 8, t, glow=g), box(7, 6.4, 4.4, 9, 6.8, 7.6, t, glow=g)], shown((8, 3.8, 6), beat, a, b), slide((0, 0, -1), curve(beat, [(0, 0), (4.4, 0), (5, 4), (beat, 4)], ease=True)), when=RUN)
    return rig((1, 1, 1), still, half(-1), half(1), ladle, stream, bar("hot", True, 3, 4.2), bar("ingot", False, 4.2, 5.4), puffs((8, 8.6, 6), 6, 3, 3, .8, "puff"), lamp(2.6, 6.4, 6))


def coil_still():
    """A hand pump squeezes air through a cold copper coil; frost gathers and drops run off."""
    beat = 1.6
    still = group([
        box(.6, 0, 1, 15.4, 1.4, 15.4, "cast_rivet"), drum("y", (10.6, 0, 9), 3.8, (1.4, 14), "vent", "cast", hollow=3, sides=14), *[drum("y", (10.6, 0, 9), 4.2, (y, y + .8), "brass", hollow=3, sides=14) for y in (1.4, 7.4, 13.2)], drum("y", (10.6, 0, 9), 2.4, (14, 15.4), "ceramic", "froth", sides=12),
        *[drum("y", (10.6, 0, 9), 4.7, (3 + 1.3 * k, 3.6 + 1.3 * k), "copper", hollow=3.9, sides=14) for k in range(3)], *[drum("y", (10.6, 0, 9), 4.7, (8.8 + 1.3 * k, 9.4 + 1.3 * k), "copper", hollow=3.9, sides=14) for k in range(3)],
        drum("y", (3.4, 0, 9), 2.2, (1.4, 8), "green", "brass", sides=12), drum("x", (0, 3, 9), .6, (5, 7.4), "copper", sides=8), *[box(3, 8, z, 3.8, 14, z + .8, "cast") for z in (5.8, 11.4)], drum("z", (3.4, 13.4, 0), .6, (5.4, 12.6), "brass", sides=8),
        box(9.8, 2.2, 2.6, 11.4, 3, 5.4, "bright"), drum("y", (10.6, 0, 3), 1.5, (1.4, 2), "steel", "water", sides=10),
    ])
    rod = group([drum("y", (3.4, 0, 9), .6, (7, 12.4), "bright", sides=8)], slide((0, 1, 0), curve(beat, [(0, -1.2), (beat / 2, 1.2), (beat, -1.2)], ease=True)))
    arm = group([box(2.8, 13, 8.4, 4, 14, 9.6, "timber"), box(3, 13, 1, 3.8, 13.8, 15, "timber"), drum("x", (0, 13.4, 1.6), .7, (1.4, 5.4), "brass", sides=8)], swing("x", (3.4, 13.4, 9), curve(beat, [(0, 14), (beat / 2, -14), (beat, 14)], ease=True)))
    drip = [group([box(10.2, 2.2, 2.4, 11, 3, 3.2, "cyan", glow=True)], slide((0, -1, 0), curve(1, [(0, 0), (1, 1.6)], phase=.33 * k)), swell((10.6, 2.6, 2.8), curve(1, [(0, .2), (.6, 1), (1, .4)], phase=.33 * k)), when=RUN) for k in range(3)]
    return rig((1, 1, 1), still, rod, arm, drip, puffs((10.6, 15.6, 9), 5, 4, 2.4, 1, "puff", (0, -3)), lamp(14, 1.4, 14))


RIGS = {f.__name__: f for f in (box_furnace, fan_cooler, jar_cell, plate_cell, tilt_pot, mould_box, coil_still)}
BLOCKS = {
    "furnace_t2": "box_furnace", "cooler_t2": "fan_cooler", "electrolyzer_t1": "jar_cell", "electrolyzer_t2": "plate_cell",
    "melter_t2": "tilt_pot", "caster_t2": "mould_box", "air_separator_t2": "coil_still",
}
