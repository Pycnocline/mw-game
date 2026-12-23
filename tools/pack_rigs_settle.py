"""One-block gear of the first workshops: boiler, steam tank, pump, still, saw table, spinning wheel,
loom, drying rack and rubbish burner."""
import math

from pack_rig_kit import box, curve, drum, gear, group, lamp, puffs, rig, shown, slide, spin, swell, swing, wheel
from pack_rigs_hearth import flames

RUN = ["run"]


def rocking(axis, pivot, period, reach, phase=0, count=16):
    """A steady sway of `reach` degrees either way."""
    return swing(axis, pivot, curve(period, [(period * k / count, reach * math.sin(math.tau * (k / count + phase))) for k in range(count + 1)]))


def small_boiler():
    """A riveted copper pot over a brick firebox, with a gauge glass and a hopping safety valve."""
    still = group([
        box(.6, 0, 1, 15.4, 1.4, 15.4, "stone"), box(1.4, 1.4, 2, 5, 6, 15, "brick"), box(11, 1.4, 2, 14.6, 6, 15, "brick"), box(5, 1.4, 12, 11, 6, 15, "brick"), box(5, 5, 2, 11, 6, 12, "brick"), box(5, 1.4, 3, 11, 2, 12, "ember", glow=True), *[box(5.6 + 1.5 * k, 1.4, 2.2, 6 + 1.5 * k, 5, 2.6, "cast") for k in range(4)],
        drum("y", (8, 0, 8.6), 6, (6, 12), "copper", "bronze", sides=18), *[drum("y", (8, 0, 8.6), 6.3, (y, y + .8), "bronze", sides=18) for y in (6, 11.2)], drum("y", (8, 0, 8.6), 4.6, (12, 13.6), "copper", sides=16), drum("y", (8, 0, 8.6), 2.4, (13.6, 14.4), "bronze", sides=12),
        drum("y", (12.6, 0, 13), 1.5, (6, 16), "cast", "soot", sides=10), drum("y", (12.6, 0, 13), 1.9, (15, 16), "bronze", hollow=1.3, sides=10), drum("z", (5.4, 9.2, 0), 1.7, (2.2, 3.2), "bronze", "gauge", sides=12), box(9.6, 7.4, 2.4, 10.4, 11, 3, "water"), *[box(9.4, y, 2.2, 10.6, y + .5, 3.2, "bronze") for y in (7, 11)], drum("x", (0, 10.4, 8.6), .7, (.4, 2.4), "copper", sides=8), drum("x", (0, 10.4, 8.6), 1.1, (0, .6), "bronze", sides=8),
    ])
    valve = group([drum("y", (8, 0, 8.6), .7, (14.4, 15.4), "brass", sides=8), box(5, 15.2, 8.2, 9, 15.7, 9, "steel"), drum("y", (5.4, 0, 8.6), .8, (14, 15.2), "cast", sides=8)], slide((0, 1, 0), curve(1.3, [(0, 0), (.08, .5), (.2, 0), (.3, .35), (.42, 0), (1.3, 0)])), when=RUN)
    rest = group([drum("y", (8, 0, 8.6), .7, (14.4, 15.4), "brass", sides=8), box(5, 15.2, 8.2, 9, 15.7, 9, "steel"), drum("y", (5.4, 0, 8.6), .8, (14, 15.2), "cast", sides=8)], when=["idle", "fault"])
    return rig((1, 1, 1), still, valve, rest, flames([(6.4, 2, 5), (8.2, 2, 7), (9.8, 2, 4.6), (7.2, 2, 9)], tall=3, wide=.8), puffs((8, 16, 8.6), 5, 2, 1.3, .8, "puff"), puffs((12.6, 16.6, 13), 9, 4, 2.2, 1.2, "smoke"))


def steam_drum():
    """A banded copper drum lying in cradles, its gauge needle quivering."""
    at = (0, 8.4, 8)
    still = group([
        *[box(x, 0, 2.4, x + 2, 2.4, 13.6, "timber") for x in (2.4, 11.6)], *[box(x, 2.4, z, x + 2, 5, z + 2.4, "timber") for x in (2.4, 11.6) for z in (2.8, 10.8)], drum("x", at, 5.8, (1.6, 14.4), "copper", "bronze", sides=18), *[drum("x", at, 6.1, (x, x + 1), "bronze", sides=18) for x in (2.8, 7.5, 12.2)], *[drum("x", at, 3.6, (a, a + .8), "bronze", sides=14) for a in (.8, 14.4)], *[drum("x", at, 1.3, (a, a + .8), "brass", sides=8) for a in (0, 15.2)],
        drum("y", (8, 0, 8), 1.4, (14, 16), "bronze", sides=10), drum("z", (8, 8.4, 0), 2.2, (1.6, 2.6), "bronze", "gauge", sides=14),
    ])
    needle = group([box(7.7, 8.4, 1.2, 8.3, 10.2, 1.6, "red")], swing("z", (8, 8.4, 1.4), curve(1.4, [(0, -30), (.3, -36), (.7, -28), (1.1, -34), (1.4, -30)])), when=RUN)
    low = group([box(7.7, 8.4, 1.2, 8.3, 10.2, 1.6, "red", turn=("z", 80, (8, 8.4, 1.4)))], when=["idle", "fault"])
    return rig((1, 1, 1), still, needle, low, puffs((8, 16, 8), 3, 2, 1.8, .6, "puff"))


def beam_pump():
    """A steam piston rocks a beam that lifts water out of a well pipe into a trough."""
    beat, pivot = 2.0, (8, 12.6, 8)
    still = group([
        box(.6, 0, 2, 15.4, 1.4, 14, "stone"), *[box(7, 1.4, z, 9, 13.4, z + 1.2, "timber") for z in (5, 9.8)], drum("y", (3.4, 0, 8), 2, (1.4, 7), "bronze", "brass", sides=12), drum("y", (3.4, 0, 8), 2.3, (6.4, 7.2), "brass", sides=12), drum("y", (12.6, 0, 8), 1.6, (1.4, 8.4), "copper", "bronze", sides=12), drum("y", (12.6, 0, 8), 2, (7.8, 8.6), "bronze", hollow=1.2, sides=12), box(12, 6, 3.6, 13.2, 7, 7, "copper"),
        box(10, 1.4, 2.2, 15.2, 2.2, 6, "darkwood"), *[box(10, 2.2, z, 15.2, 4, z + .7, "timber") for z in (2.2, 5.3)], *[box(x, 2.2, 2.9, x + .7, 4, 5.3, "timber") for x in (10, 14.5)], box(10.7, 2.2, 2.9, 14.5, 3.3, 5.3, "water"), drum("x", (0, 3.4, 8), .7, (.2, 2), "copper", sides=8),
    ])
    beam = group([box(2.6, 11.8, 7.2, 13.4, 13.4, 8.8, "timber"), *[box(x, 11, 6.9, x + 1.6, 14, 9.1, "bronze") for x in (2.2, 12.2)], drum("z", (8, 12.6, 0), .8, (4.6, 11.4), "steel", sides=8)], rocking("z", pivot, beat, 13))
    rod = lambda x, y, s: group([drum("y", (x, 0, 8), .5, (y, 12.4), "bright", sides=8)], slide((0, 1, 0), curve(beat, [(beat * k / 16, s * 1.05 * math.sin(math.tau * k / 16)) for k in range(17)])))
    gush = [group([box(12.2, 3.3, 3.4, 13, 6.2, 4, "water")], shown((12.6, 6.2, 3.7), beat, .3, 1.1), when=RUN)]
    return rig((1, 1, 1), still, beam, rod(3.4, 5, -1), rod(12.6, 6, 1), gush, puffs((3.4, 8, 5.6), 4, 2, 1, .7, "puff", (-1, -2)))


def sun_still():
    """A glazed tray tilted to the sun; drops bead on the glass and run to a jar."""
    tilt = ("x", -24, (8, 4, 3))
    still = group([
        *[box(x, 0, z, x + 1.4, h, z + 1.4, "timber") for x in (1, 13.6) for z, h in ((2, 4), (12.6, 9))], box(1, 3, 2, 15, 4.4, 14.4, "darkwood", turn=tilt), box(2, 4.4, 3, 14, 5, 13.4, "soot", turn=tilt), box(2, 5, 3, 14, 5.4, 13.4, "water", turn=tilt), *[box(x, 4.4, 2, x + 1, 7, 14.4, "bronze", turn=tilt) for x in (1, 14)], *[box(1, 4.4, z, 15, 7, z + 1, "bronze", turn=tilt) for z in (2, 13.4)], *[box(x, 6.6, 3, x + .5, 7.1, 13.4, "bronze", turn=tilt) for x in (5.3, 9.6)],
        drum("y", (8, 0, 1.4), 1.3, (0, 3), "ceramic", "water", sides=10), box(7.6, 3, 1, 8.4, 4, 2.6, "copper"),
    ])
    beads = [group([box(3 + 1.9 * k, 6.3, 11.6, 3.7 + 1.9 * k, 6.8, 12.4, "bright", turn=tilt)], slide((0, -.41, -.91), curve(3.4, [(0, 0), (1, .4), (3.4, 8.4)], phase=.57 * k)), swell((3.3 + 1.9 * k, 9.6, 10), curve(3.4, [(0, 0), (.5, 1), (3.3, 1), (3.4, 0)], phase=.57 * k)), when=RUN) for k in range(6)]
    drip = [group([box(7.7, 3, 1.1, 8.3, 3.7, 1.7, "water")], slide((0, -1, 0), curve(.9, [(0, 0), (.4, .2), (.9, 1.4)])), when=RUN)]
    return rig((1, 1, 1), still, beads, drip, puffs((8, 9.4, 9), 3, 3, 3, .6, "puff"))


def saw_table():
    """A log rides a sliding bed through a big toothed blade and falls into boards."""
    beat = 5.0
    still = group([
        *[box(x, 0, z, x + 1.8, 6, z + 1.8, "timber") for x in (1, 13.2) for z in (2, 12.2)], box(.6, 6, 1.4, 7.2, 7.4, 14.6, "darkwood"), box(8.8, 6, 1.4, 15.4, 7.4, 14.6, "darkwood"), *[box(.6, 7.4, z, 15.4, 8, z + .8, "bright") for z in (4, 11.2)], box(1.4, 1.6, 6.8, 14.6, 2.6, 9.2, "timber"), box(11, 2.6, 5.6, 14.4, 6, 10.4, "green_rivet"), drum("x", (0, 4.4, 8), 1.3, (9.4, 11), "brass", sides=10), box(1.4, 0, 5, 7, .8, 11, "leather"),
    ])
    blade = group([*gear("x", (0, 7.4, 8), 5, (7.7, 8.3), "bright", teeth=16, tooth=.8), drum("x", (0, 7.4, 8), 1.4, (7.2, 8.8), "brass", sides=10)], spin("x", (0, 7.4, 8), .5))
    go = slide((1, 0, 0), curve(beat, [(0, 0), (.4, 0), (3.6, 9.4), (4.2, 9.4), (beat, 0)], ease=True))
    log = group([drum("x", (0, 9.9, 7.9), 1.9, (.4, 6), "timber", "leather", sides=10)], shown((3, 10, 8), beat, 0, 2.2), go, when=RUN)
    boards = [group([box(.4, 8.1 + 1.2 * k, 6.2, 6, 9.1 + 1.2 * k, 9.7, "timber")], shown((3, 10, 8), beat, 2.2, 4.1), go, when=RUN) for k in range(3)]
    chips = [group([box(7.6, 8.6, 5.6, 8.3, 9.2, 6.3, "leather")], slide((.5 * (-1) ** k, 0, -1), curve(.6, [(0, 0), (.6, 5)], phase=.15 * k)), slide((0, 1, 0), curve(.6, [(0, 0), (.25, 2), (.6, -3)], phase=.15 * k)), when=RUN) for k in range(4)]
    return rig((1, 1, 1), still, blade, log, boards, chips, lamp(13, 8, 12.6))


def spinning_wheel():
    """A treadle wheel draws wool from a distaff onto a fat bobbin."""
    at, turn = (5.4, 7.4, 0), 2.4
    still = group([
        *[box(x, 0, z, x + 1.2, 4.6, z + 1.2, "darkwood") for x in (1.4, 13) for z in (4, 10.8)], box(.8, 4, 6, 15.2, 5.4, 10, "timber"), box(1.2, 3.4, 4, 14.4, 4.4, 5.2, "timber"), box(1.2, 3.4, 10.8, 14.4, 4.4, 12, "timber"), *[box(4.8, 5.4, z, 6, 8.2, z + .8, "darkwood") for z in (5.6, 9.6)], *[box(12, 5.4, z, 13, 9.6, z + .8, "darkwood") for z in (5.6, 9.6)], box(13.8, 5.4, 7.6, 14.6, 15.4, 8.4, "timber"), drum("y", (14.2, 0, 8), 1.7, (11, 15.6), "white", sides=9),
        box(12.9, 11.4, 7.8, 13.2, 11.8, 8.2, "thread"),
    ])
    big = group([*wheel("z", at, 6.4, (7.4, 8.6), "timber", "darkwood", 8, hub=1.2, thick=1, sides=20), drum("z", at, .5, (5.4, 10.6), "steel", sides=8)], spin("z", at, turn))
    bobbin = group([drum("z", (12.5, 9, 0), 1.5, (6.6, 9.4), "thread", sides=10), *[drum("z", (12.5, 9, 0), 2, (z, z + .4), "darkwood", sides=10) for z in (6.4, 9.2)]], spin("z", (12.5, 9, 0), .4))
    band = group([box(5.4, 13.6, 7.8, 12.6, 13.9, 8.2, "thread", turn=("z", -24, (5.4, 13.7, 0))), box(5.4, 1, 7.8, 12.6, 1.3, 8.2, "thread", turn=("z", 42, (5.4, 1.1, 0)))])
    treadle = group([box(3, .8, 6, 9, 1.4, 10, "darkwood")], rocking("z", (3, 1, 8), turn, 7))
    return rig((1, 1, 1), still, big, bobbin, band, treadle)


def frame_loom():
    """A timber loom: shafts swap, the shuttle flies, the beater knocks and the cloth roll turns."""
    beat = 2.0
    still = group([
        *[box(x, 0, z, x + 1.4, 15.4, z + 1.4, "timber") for x in (.8, 13.8) for z in (2.4, 12.2)], *[box(.8, y, z, 15.2, y + 1.2, z + 1.4, "timber") for y, z in ((14.2, 2.4), (14.2, 12.2), (1.4, 12.2))], *[box(x, y, 3.8, x + 1.2, y + 1.2, 12.2, "darkwood") for x in (.9, 13.9) for y in (6, 14.2)], drum("x", (0, 8, 13), 1.6, (2.2, 13.8), "thread", "darkwood", sides=12),
        *[box(2.8 + .85 * k, 8.1, 7, 3.1 + .85 * k, 8.4, 13, "white") for k in range(13)], box(2.8, 8, 3.6, 13.4, 8.3, 6.6, "canvas"), box(2, 6.6, 3, 14, 7.6, 4, "timber"),
    ])
    roll = group([drum("x", (0, 5, 3.6), 1.7, (2.4, 13.6), "canvas", "darkwood", sides=10), *[box(1.6, 4.6, 3.2, 2.4, 7, 4, "darkwood", turn=("x", 90 * k, (0, 5, 3.6))) for k in range(4)]], spin("x", (0, 5, 3.6), 16))
    frame = lambda z, s: group([box(2.4, 12, z, 13.8, 12.8, z + .7, "darkwood"), box(2.4, 5, z, 13.8, 5.8, z + .7, "darkwood"), *[box(3 + 1.7 * k, 5.8, z + .2, 3.3 + 1.7 * k, 12, z + .5, "light") for k in range(7)]], slide((0, 1, 0), curve(beat, [(0, s), (beat * .4, s), (beat * .5, -s), (beat * .9, -s), (beat, s)], ease=True)))
    beater = group([box(1.9, 2, 7.2, 2.7, 9.6, 7.9, "timber"), box(13.3, 2, 7.2, 14.1, 9.6, 7.9, "timber"), box(1.9, 9, 7, 14.1, 10, 8.1, "timber"), *[box(3 + .85 * k, 7, 7.4, 3.2 + .85 * k, 9, 7.7, "brass") for k in range(13)]], swing("x", (8, 2, 7.5), curve(beat / 2, [(0, 0), (.6, 0), (.75, 10), (.85, 9), (1, 0)], ease=True)))
    shuttle = group([box(1.6, 8.5, 5.9, 4, 9.2, 6.7, "bronze"), box(2.2, 9.2, 6, 3.4, 9.5, 6.6, "thread")], slide((1, 0, 0), curve(beat, [(0, 0), (.1, 0), (.5, 10.4), (1.1, 10.4), (1.5, 0), (beat, 0)], ease=True)))
    return rig((1, 1, 1), still, roll, frame(9, 1), frame(10.4, -1), beater, shuttle)


def drying_frame():
    """Herbs and strips of meat sway on lines under a little pitched roof."""
    still = [*[box(x, 0, z, x + 1.2, 12.4, z + 1.2, "timber") for x in (1, 13.8) for z in (3, 11.8)], *[box(1, y, z, 15, y + .8, z + .8, "darkwood") for y in (11, 6) for z in (3.2, 12)], *[box(x, 11, 3.4, x + .8, 11.8, 12.6, "darkwood") for x in (1.2, 14)], box(.2, 12, .6, 15.8, 12.8, 8.6, "timber", turn=("x", -20, (8, 12, .6))), box(.2, 12, 7.4, 15.8, 12.8, 15.4, "timber", turn=("x", 20, (8, 12, 15.4))), box(.4, 14.6, 7.4, 15.6, 15.4, 8.6, "darkwood"), *[box(2, y, z, 14, y + .3, z + .3, "light") for y in (10.6, 5.7) for z in (5.6, 10)]]
    hung = []
    for n, (y, z) in enumerate(((10.6, 5.6), (10.6, 10), (5.7, 5.6))):
        for k in range(5):
            x, tex = 2.8 + 2.4 * k, ("green", "leather", "red", "green", "leather")[(k + 2 * n) % 5]
            hung.append(group([box(x - .15, y - .8, z, x + .15, y, z + .3, "light"), box(x - .8, y - 3.8, z - .1, x + .8, y - .8, z + .4, tex), box(x - .45, y - 4.6, z - .1, x + .45, y - 3.8, z + .4, tex)], rocking("x", (x, y, z), 2.6, 7, .13 * k + .3 * n, 12)))
    return rig((1, 1, 1), group(still), hung, puffs((8, 6, 8), 5, 3, 3.4, .6, "puff"))


def rubbish_burner():
    """A squat iron stove: scraps drop down the chute, the grate glows, a little dynamo hums on its side."""
    beat = 3.0
    still = group([
        *[box(x, 0, z, x + 1.8, 1.6, z + 1.8, "cast") for x in (1.4, 9) for z in (2.4, 12)], box(1, 1.6, 2, 11, 10, 14.4, "cast_rivet"), box(.6, 9.4, 1.6, 11.4, 10.4, 14.8, "steel_rivet"), box(2.4, 2.6, 1.6, 9.6, 6.4, 2.2, "fire", glow=True), *[box(2.6 + 1.6 * k, 2.4, 1.2, 3.2 + 1.6 * k, 6.6, 1.8, "cast") for k in range(5)], box(2, 6.8, 1.5, 10, 7.6, 2.1, "brass"),
        *[box(3 - .8, 10.4, z, 8 + .8, 14, z + .8, "green_rivet") for z in (3.4, 8.6)], *[box(x, 10.4, 4.2, x + .8, 14, 8.6, "green_rivet") for x in (2.2, 8)], drum("y", (6, 0, 12), 1.6, (10.4, 16), "cast", "soot", sides=10), drum("y", (6, 0, 12), 2, (13, 13.8), "brass", sides=10),
        box(11, 1.6, 4, 15.4, 2.8, 13, "cast"), drum("z", (13.2, 5.6, 0), 2.4, (5.6, 11.6), "coil_across", "green_rivet", sides=14), *[drum("z", (13.2, 5.6, 0), 2.7, (z, z + .8), "green", sides=14) for z in (5.4, 11)], drum("y", (13.2, 0, 8.6), .6, (8, 10), "ceramic", sides=8),
    ])
    fanw = group([drum("z", (13.2, 5.6, 0), 1, (3.8, 5.4), "brass", sides=8), *[box(13.2, 5, 4.2, 15.4, 6.2, 4.6, "bright", turn=("z", 72 * k, (13.2, 5.6, 0))) for k in range(5)]], spin("z", (13.2, 5.6, 0), .6))
    scraps = [group([box(4.4 + k, 14, 5.4 + k * .6, 6.2 + k, 15.6, 7 + k * .6, t)], slide((0, -1, 0), curve(beat, [(0, 0), (.5, .4), (1.1, 5), (beat, 5)], phase=1.5 * k)), swell((5.3 + k, 14.8, 6.2 + k * .6), curve(beat, [(0, 0), (.3, 1), (1, 1), (1.1, 0), (beat, 0)], phase=1.5 * k)), when=RUN) for k, t in enumerate(("leather", "timber"))]
    return rig((1, 1, 1), still, fanw, scraps, flames([(3.6, 3, 1.4), (6, 3, 1.4), (8.4, 3, 1.4)], tall=3, wide=.7), puffs((6, 16.4, 12), 9, 4, 2, 1.3, "smoke"), lamp(10, 10.4, 7))


RIGS = {f.__name__: f for f in (small_boiler, steam_drum, beam_pump, sun_still, saw_table, spinning_wheel, frame_loom, drying_frame, rubbish_burner)}
BLOCKS = {
    "boiler_small_t0": "small_boiler", "steam_tank_t0": "steam_drum", "water_pump_t0": "beam_pump", "solar_still_t0": "sun_still", "sawmill_t1": "saw_table", "spinner": "spinning_wheel", "loom": "frame_loom", "drying_rack": "drying_frame", "incinerator_t1": "rubbish_burner",
}
