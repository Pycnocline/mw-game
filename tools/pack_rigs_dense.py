"""Heavy plant of the information age and after: a six-ram press, bulk drills that reach out over the ore
root in front of them, a fuel ring and a cooling hall."""
import math

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, shown, slide, sparks, spin, swell
from pack_rigs_chip import cabinet
from pack_rigs_heavy import desk
from pack_rigs_power import pulse
from pack_rigs_substation import fan, fins
from pack_rigs_works import rail

RUN = ["run"]


def dense_press():
    """Six rams close on a glowing seed in the middle of a cage taller than a house. 11 x 11 x 11."""
    c, beat = (88, 92, 98), 6.0
    still = [box(0, 0, 0, 176, 1.6, 176, "gray"), box(0, 1.6, 14, 176, 2, 15.6, "hazard"), drum("y", (c[0], 0, c[2]), 40, (1.6, 8), "graphite", sides=32), drum("y", (c[0], 0, c[2]), 41, (5, 6.4), "violet", hollow=39, sides=32)]
    # cage: four columns, two crowns
    for x in (18, 142):
        for z in (30, 150):
            still += [box(x, 1.6, z, x + 16, 158, z + 16, "white"), box(x - 2, 1.6, z - 2, x + 18, 10, z + 18, "graphite"), *[box(x - .6, h, z - .6, x + 16.6, h + 1.6, z + 16.6, "violet") for h in (40, 80, 120)]]
    still += [*[box(16, h, z, 160, h + 14, z + 14, "white") for h in (150,) for z in (31, 151)], *[box(x, 150, 31, x + 14, 164, 165, "white") for x in (19, 143)], box(16, 152, 30.4, 160, 153.4, 31.1, "cyan", glow=True), box(50, 150, 60, 126, 168, 136, "graphite"), *[box(20, 84, z, 34, 100, z + 14, "gray") for z in (91,)], *[box(142, 84, z, 156, 100, z + 14, "gray") for z in (91,)]]
    # ram cylinders: up, down, east, west, back; the front one is split so the seed can be seen
    still += [drum("y", (c[0], 0, c[2]), 17, (124, 150), "white", "gray", sides=24), drum("y", (c[0], 0, c[2]), 18.4, (124, 128), "brass", sides=24), drum("y", (c[0], 0, c[2]), 17, (8, 58), "white", "gray", sides=24), drum("y", (c[0], 0, c[2]), 18.4, (54, 58), "brass", sides=24)]
    for a, b, ring in ((20, 56, 52), (120, 156, 120)):
        still += [drum("x", (0, c[1], c[2]), 15, (a, b), "white", "gray", sides=24), drum("x", (0, c[1], c[2]), 16.4, (ring, ring + 4), "brass", sides=24)]
    still += [drum("z", (c[0], c[1], 0), 15, (130, 168), "white", "gray", sides=24), drum("z", (c[0], c[1], 0), 16.4, (130, 134), "brass", sides=24), box(80, 1.6, 156, 96, 150, 166, "gray")]
    # hydraulics
    still += [*[drum("y", (x, 0, 164), 8, (1.6, 60), "red", "bright", sides=18) for x in (48, 128)], *[drum("y", (x, 0, 164), 3, (60, 88), "bright", sides=12) for x in (48, 128)], *cabinet(4, 1.6, 60, 16, 66, 116), *cabinet(162, 1.6, 60, 174, 66, 116), *desk(80), *rail(6, 72, 26, 1.6), *rail(104, 170, 26, 1.6)]
    push = curve(beat, [(0, 0), (1, 0), (3, 1), (4, 1), (4.6, 0), (beat, 0)], ease=True)
    ram = lambda solids, way: group(solids, slide(way, {**push, "keys": [[t, v * 14] for t, v in push["keys"]]}))
    head = lambda axis, sign: (lambda i: [min(c[i] + sign * 24, c[i] + sign * 34), max(c[i] + sign * 24, c[i] + sign * 34)])("xyz".index(axis))
    rams = []
    for axis, sign in (("y", 1), ("y", -1), ("x", 1), ("x", -1), ("z", 1)):
        i = "xyz".index(axis)
        way = [0, 0, 0]
        way[i] = -sign
        near, far = c[i] + sign * 34, c[i] + sign * 48
        lo, hi = [v - 9 for v in c], [v + 9 for v in c]
        lo[i], hi[i] = head(axis, sign)
        rams.append(ram([drum(axis, c, 8, (min(near, far), max(near, far)), "bright", sides=18), box(*lo, *hi, "steel_rivet")], way))
    seed = lambda size, tex, glow, when, *ops: group([box(c[0] - size, c[1] - size, c[2] - size, c[0] + size, c[1] + size, c[2] + size, tex, glow=glow)], *ops, when=when)
    squeeze = swell(c, curve(beat, [(0, 0), (.6, 1), (1, 1), (3, .62), (4, .62), (5.2, .62), (5.6, 0), (beat, 0)], ease=True))
    glow = [seed(15, "ore", False, RUN, squeeze, shown(c, beat, 0, 2)), seed(15, "violet", True, RUN, squeeze, shown(c, beat, 2, beat)), seed(8, "graphite", False, ["idle", "fault"])]
    halo = group([drum("z", c, 25, (c[2] - 27, c[2] - 24), "cyan", hollow=23, sides=32, glow=True)], swell(c, curve(beat, [(0, 0), (2.8, 0), (3.1, .7), (3.9, 1), (4.3, 0), (beat, 0)])), when=RUN)
    return rig((11, 11, 11), group(still), rams, glow, halo, sparks(c, beat, 3, 46, count=12, life=1, up=8), *[puffs((x, 126, 98), 14, 3, beat / 2, 3, "puff", (d, 0)) for x, d in ((64, -10), (112, 10))], lamp(88, 168, 98))


def _drill(size, tall, bore, stack, period, trim):
    """A crawler rig whose mast stands behind the hole and holds the string over the home cell in front."""
    w, h, d = size
    mid, top = 16 * (w // 2) + 8, 16 * h
    x0, x1, z1 = mid - 8 * w + 10, mid + 8 * w - 10, 16 * d
    mast = 19  # its front face
    arm = 9 + bore
    still = [
        # tracks with rollers, deck, cab and power pack
        *[box(a, 1, mast + 2, a + 10, 11, z1 - 2, "graphite") for a in (x0, x1 - 10)], *[drum("x", (0, 6, z), 5.6, (a - .4, a + 10.4), "cast", "steel", sides=14) for a in (x0, x1 - 10) for z in range(mast + 8, z1 - 6, 12)], box(x0 + 2, 11, mast + 2, x1 - 2, 16, z1 - 1, "graphite"), box(x0 + 2, 15.6, mast + 1.4, x1 - 2, 17, z1 - .4, "hazard", up="vent"),
        *cabinet(x1 - 24, 17, mast + 10, x1 - 3, 46, mast + 32), box(x1 - 22, 28, mast + 9.4, x1 - 5, 42, mast + 10.1, "water"), box(x0 + 4, 17, mast + 24, x1 - 26, 42, z1 - 4, trim), *[box(x0 + 3.4, 21, mast + 28 + 7 * k, x0 + 4.1, 38, mast + 32 + 7 * k, "vent") for k in range(max(1, (z1 - mast - 36) // 7))], *[drum("y", (x0 + 9 + 9 * k, 0, z1 - 10), 3, (42, 56), "bright", "soot", sides=12) for k in range(stack)],
        # mast: two lattice posts, crown out over the hole
        *[box(mid + s - 2, 4, mast + b, mid + s + 2, top - 10, mast + b + 3, trim) for s in (-arm, arm) for b in (0, 10)], *[box(mid + s - 1.4, 18 + 14 * k, mast, mid + s + 1.4, 19.6 + 14 * k, mast + 13, trim) for s in (-arm, arm) for k in range((top - 34) // 14)], *[box(mid - arm, 26 + 28 * k, mast + 10.6, mid + arm, 28 + 28 * k, mast + 12.4, trim) for k in range((top - 44) // 28 + 1)], box(mid - arm - 3, top - 12, 1, mid + arm + 3, top - 4, mast + 14, "white"), box(mid - arm - 3.4, top - 9, .4, mid + arm + 3.4, top - 7.4, mast + 14.4, "cyan", glow=True), *[drum("x", (0, top - 3, z), 3, (mid - 4, mid + 4), "bright", sides=14) for z in (8, mast + 9)],
        # guide collar over the hole and its legs
        *[box(mid + s - 1.6, 0, z, mid + s + 1.6, 18, z + 3, "gray") for s in (-7, 7) for z in (1, 12)], drum("y", (mid, 0, 8), bore + 3, (14, 18), "hazard", hollow=bore + .6, sides=18), box(mid - 7, 14.6, 12, mid + 7, 17.4, mast + 2, "gray"),
        # chute carrying cuttings back, control screen on the cab side
        box(mid - arm - 13, 12, 6, mid - arm - 4, 14, mast + 26, "graphite", up="belt"), *[box(a, 14, 6, a + 1, 17, mast + 26, "gray") for a in (mid - arm - 13.6, mid - arm - 4.4)], box(mid - arm - 6, 11.4, 5, mid - bore - 3, 13.4, 12, "gray"), *[box(mid - arm - 12, 0, z, mid - arm - 10, 12, z + 2, "gray") for z in (8, mast)],
    ]
    # head slides down the mast and back while the string turns
    low, stroke = 34, top - 12 - 34 - 26
    feed = slide((0, -1, 0), curve(period, [(0, 0), (period * .72, stroke), (period * .78, stroke), (period, 0)], ease=True))
    carriage = group([box(mid - arm + 2, top - 34, 2, mid + arm - 2, top - 22, mast + 1, "white"), drum("y", (mid, 0, 8), bore + 2, (top - 38, top - 16), "graphite", "bright", sides=16), *[drum("y", (mid + s, 0, 8), 2.6, (top - 22, top - 14), "red", sides=10) for s in (-bore - 4, bore + 4)]], feed)
    string = group([drum("y", (mid, 0, 8), bore * .55, (low - stroke if low - stroke > 1 else 1, top - 37), "bright", sides=12), *[box(mid - bore, y, 7, mid + bore, y + 2, 9, "steel", turn=("y", 40 * k, (mid, 0, 8))) for k, y in enumerate(range(4, top - 44, 5))]], spin("y", (mid, 0, 8), 1.0))
    bit = group([drum("y", (mid, 0, 8), bore, (0, 6), "brass", "steel", sides=12), *[box(mid + bore - 1, 0, 7, mid + bore + 1, 5, 9, "bright", turn=("y", 60 * k, (mid, 0, 8))) for k in range(6)]], spin("y", (mid, 0, 8), 1.0))
    lumps = [group([box(mid - arm - 11 + 3 * (k % 2), 14, 8, mid - arm - 7.4 + 3 * (k % 2), 17, 11, ("ore", "copper", "stone")[k % 3])], slide((0, 0, 1), curve(3, [(0, 0), (3, mast + 14)], phase=.5 * k)), swell((mid - arm - 8, 15, 9.5), curve(3, [(0, 0), (.3, 1), (2.8, 1), (3, 0)], phase=.5 * k)), when=RUN) for k in range(6)]
    dust = [group([box(mid - 1.4, 2, 6.6, mid + 1.4, 4.8, 9.4, "smoke")], swell((mid, 3, 8), curve(1.2, [(0, 0), (.3, 1), (1.2, 0)], phase=.2 * k)), slide((math.cos(1.05 * k), .4, -abs(math.sin(1.05 * k)) * .6), curve(1.2, [(0, 0), (1.2, 12)], phase=.2 * k)), when=RUN) for k in range(6)]
    smoke = [p for k in range(stack) for p in puffs((x0 + 9 + 9 * k, 57, z1 - 10), 14, 4, 2.4, 2.4, "smoke")]
    return rig(size, group(still), carriage, string, bit, lumps, dust, smoke, lamp(x1 - 8, 46, mast + 20))


def root_drill():
    return _drill((5, 8, 6), 8, 4, 1, 8, "lamp_amber")


def deep_drill():
    return _drill((7, 11, 7), 11, 6, 2, 9, "red")


def titan_drill():
    return _drill((9, 15, 9), 15, 7, 3, 10, "white")


def fuel_ring():
    """Two beams meet inside a lying ring of magnets; bright pellets ride out along the front. 11 x 7 x 11."""
    c, y = (88, 0, 96), 46
    still = [box(0, 0, 0, 176, 1.6, 176, "white"), box(0, 1.6, 14, 176, 2, 15.4, "cyan", glow=True), drum("y", c, 72, (1.6, 5), "graphite", sides=40), drum("y", c, 68, (y - 6, y + 6), "bright", hollow=56, sides=40), drum("y", c, 24, (5, 28), "white", sides=28), drum("y", c, 18, (28, 34), "copper", sides=24), drum("y", c, 24, (66, 92), "white", sides=28), drum("y", c, 18, (60, 66), "copper", sides=24), drum("y", c, 12, (92, 104), "gray", sides=20)]
    for k in range(12):
        a = ("y", 30 * k + 15, c)
        still += [box(c[0] + 52, y - 13, c[2] - 7, c[0] + 74, y + 13, c[2] + 7, "red" if k % 2 else "white", turn=a), box(c[0] + 73.6, y - 4, c[2] - 4, c[0] + 74.4, y + 4, c[2] + 4, "cyan", turn=a, glow=True), box(c[0] + 58, 5, c[2] - 4, c[0] + 68, y - 13, c[2] + 4, "gray", turn=a)]
    still += [*[box(c[0] - 4, 76, c[2] - 4, c[0] + 72, 82, c[2] + 4, "gray", turn=("y", 90 * k + 45, c)) for k in range(4)], *[box(c[0] + 64, 1.6, c[2] - 4, c[0] + 72, 82, c[2] + 4, "gray", turn=("y", 90 * k + 45, c)) for k in range(4)], *desk(80), *cabinet(4, 1.6, 18, 34, 40, 34), box(9, 22, 17.4, 29, 34, 18.1, "screen", glow=True), box(104, 1.6, 17, 172, 10, 25, "graphite", up="belt"), *[box(104, 10, z, 172, 11.6, z + 1, "bright") for z in (16.4, 24.6)]]
    pack = [group([box(c[0] + 58, y - 3, c[2] - 6, c[0] + 66, y + 3, c[2] + 6, "cyan", glow=True)], spin("y", c, p)) for p in (1.6, -1.6)]
    pack = [group([drum("y", c, 69, (y - 1.6, y + 1.6), "cyan", hollow=67.6, sides=40, glow=True)], when=RUN)] + [group(g["solids"], *g["ops"], when=RUN) for g in pack]
    heart = [pulse([drum("y", c, 6, (34, 60), "spark", sides=14, glow=True)], (c[0], 47, c[2]), 1.6, 0, .35), pulse([drum("y", c, 11, (44, 50), "cyan", sides=18, glow=True)], (c[0], 47, c[2]), 1.6, .8, .2)]
    core = group([drum("y", c, 5, (34, 60), "gray", sides=14)], when=["idle", "fault"])
    pellets = [group([drum("y", (108, 0, 21), 2.6, (10, 15), "fire", "bright", sides=12, glow=True)], slide((1, 0, 0), curve(6, [(0, 0), (6, 60)], phase=1.5 * k)), swell((108, 12, 21), curve(6, [(0, 0), (.4, 1), (5.7, 1), (6, 0)], phase=1.5 * k)), when=RUN) for k in range(4)]
    return rig((11, 7, 11), group(still), pack, heart, core, pellets, lamp(88, 104, 96))


def cooling_hall():
    """Hot liquid runs through finned banks under two big roof fans, turning from red to blue. 7 x 5 x 5."""
    still = [
        box(0, 0, 0, 112, 2, 80, "gray"), box(0, 2, 0, 112, 2.5, 1.4, "hazard"), *[box(x, 2, z, x + 4, 56, z + 4, "green_rivet") for x in (4, 54, 104) for z in (14, 72)], box(2, 54, 12, 110, 60, 78, "green"), *[drum("y", (x, 0, 45), 25, (60, 70), "green_rivet", hollow=22, sides=28) for x in (30, 82)],
        *[s for a, b in ((10, 52), (60, 102)) for s in fins(a, b, 14, 50, 20, 70, 2.4, "gray")], *[drum("x", (0, h, 16), 3, (6, 106), t, "cast", sides=14) for h, t in ((46, "red"), (18, "copper"))], *[drum("y", (x, 0, 16), 3, (2, 46), "red", sides=14) for x in (6,)], drum("y", (106, 0, 16), 3, (2, 18), "copper", sides=14),
        *cabinet(48, 2, 3, 64, 28, 12, "green"), *[drum("z", (x, 20, 0), 2, (2.2, 3), "gauge", sides=12) for x in (52.6, 59.4)], drum("x", (0, 8, 7), 5, (72, 88), "green", "cast", sides=16), drum("x", (0, 8, 7), 6, (89, 95), "cast_rivet", sides=16), box(70, 2, 2, 98, 4, 12, "cast"), drum("y", (92, 0, 7), 2, (13, 18), "bright", sides=10),
        *[box(x, 2, 78, x + 1, 60, 79, "brass") for x in (90, 98)], *[box(90, 6 + 5 * k, 78, 99, 7 + 5 * k, 79, "brass") for k in range(11)],
    ]
    fans = [f for x, p in ((30, .9), (82, 1.1)) for f in fan("y", (x, 0, 45), 21, 63, p, 6)]
    hot = [pulse([box(12 + 14 * k, 40, 19.2, 20 + 14 * k, 44, 20, "hot", glow=True)], (16 + 14 * k, 42, 19.6), 2, .3 * k, .2) for k in range(3)]
    cool = [pulse([box(62 + 14 * k, 18, 19.2, 70 + 14 * k, 22, 20, "cyan", glow=True)], (66 + 14 * k, 20, 19.6), 2, .3 * k, .2) for k in range(3)]
    air = [p for x in (30, 82) for p in puffs((x, 72, 45), 18, 4, 2.2, 3.4, "puff", (3, 0))]
    return rig((7, 5, 5), group(still), fans, hot, cool, air, lamp(56, 28, 8))


RIGS = {f.__name__: f for f in (dense_press, root_drill, deep_drill, titan_drill, fuel_ring, cooling_hall)}
BLOCKS = {"dense_compressor": "dense_press", "bulk_drill_t1": "root_drill", "bulk_drill_t2": "deep_drill", "bulk_drill_t3": "titan_drill", "star_fuel_synthesizer": "fuel_ring", "hot_medium_cooler": "cooling_hall"}
