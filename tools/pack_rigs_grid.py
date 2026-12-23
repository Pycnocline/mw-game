"""Grid stations taken apart: the late transformers and the sections they need beside them. A switchyard
transformer with its breaker bay, a gas-insulated core with its sealed breakers, a floating
superconducting ring with the plant that keeps it cold."""
import math

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, slide, spin, swell, swing
from pack_rigs_chip import cabinet
from pack_rigs_heavy import desk
from pack_rigs_power import bushing, pulse
from pack_rigs_substation import RUN, corona, fan, fins
from pack_rigs_works import rail

PHASES = (64, 104, 144)


def bead(x, y, z0, reach, phase):
    """Power running back along an overhead line."""
    return group([box(x - 1.6, y - 1.6, z0, x + 1.6, y + 1.6, z0 + 4, "cyan", glow=True)], slide((0, 0, 1), curve(1.8, [(0, 0), (1.8, reach)], phase=phase)), swell((x, y, z0 + 2), curve(1.8, [(0, 0), (.3, 1), (1.5, 1), (1.8, 0)], phase=phase)), when=RUN)


def yard_transformer():
    """A grid transformer between fire walls, cooler banks at both ends, three lines coming in overhead. 13 x 8 x 8."""
    still = [
        box(0, 0, 0, 208, 1, 128, "gray"), box(0, 1, 14, 208, 1.3, 16, "hazard"),
        # gravel pit, fire walls
        box(34, 1, 28, 174, 3, 124, "stone"), *[box(x, 1, 24, x + 10, 96, 126, "white") for x in (14, 184)], *[box(x, 96, 23, x + 12, 99, 127, "graphite") for x in (13, 183)], *[box(x, 40, 23.4, x + 10, 44, 24, "red") for x in (14, 184)],
        # tank
        *[box(44, 3, z, 164, 8, z + 6, "graphite") for z in (50, 88)], box(52, 8, 44, 156, 66, 100, "white"), box(49, 64, 41, 159, 69, 103, "gray"), *[box(x, 9, 42.6, x + 3, 64, 101.4, "gray") for x in (68, 90, 115, 137)], box(51, 14, 43, 157, 16.4, 101, "gray"), box(76, 26, 42, 132, 42, 43.6, "graphite"), box(78, 32, 41.4, 130, 33.4, 42.2, "cyan", glow=True),
        # cooler banks at both ends
        *[s for a, b in ((28, 46), (162, 180)) for s in fins(a, b, 14, 62, 46, 98, 3, "light", 1.4)], *[drum("x", (0, h, 72), 2.6, (a, a + 8), "bright", sides=12) for a in (45, 155) for h in (20, 57)],
        # conservator over the back edge
        drum("x", (0, 90, 104), 8, (62, 130), "white", "gray", sides=22), *[drum("x", (0, 90, 104), 8.4, (x, x + 2), "cyan", sides=22) for x in (72, 118)], *[box(x, 66, 96, x + 4, 84, 110, "gray") for x in (74, 112)], drum("y", (96, 0, 102), 1.6, (68, 84), "bright", sides=10),
        # high side bushings with grading rings, low side bushings, the lines overhead
        *[s for x in PHASES for s in bushing(x, 60, 69, 122, 5, "brick", step=4)], *[drum("y", (x, 0, 60), 6.6, (116, 117.6), "bright", hollow=5.6, sides=20) for x in PHASES], *[s for x in (76, 92, 108, 124) for s in bushing(x, 86, 69, 84, 3, step=2.8)], *[drum("z", (x, 115, 0), 1.1, (0, 61), "bright", sides=8) for x in PHASES],
        *desk(96), *rail(26, 90, 20, 1), *rail(116, 182, 20, 1),
    ]
    fans = [f for a in (37, 171) for h in (26, 48) for f in fan("z", (a, h, 0), 9, 43, .7, 6)]
    return rig((13, 8, 8), group(still), fans, [bead(x, 115, 2, 52, .6 * k) for k, x in enumerate(PHASES)], lamp(104, 45, 42))


def breaker_bay():
    """A gantry carrying three lines, and breakers whose arms fold down when the switch opens. 13 x 10 x 5."""
    still = [
        box(0, 0, 0, 208, 1, 80, "gray"), box(0, 1, 14, 208, 1.3, 16, "hazard"),
        # gantry
        *[box(x + a, 1, z, x + a + 3, 150, z + 3, "gray") for x in (22, 176) for a in (0, 9) for z in (56, 65)], *[box(x, 14 + 17 * k, z, x + 12, 15.6 + 17 * k, z + 3, "gray") for x in (22, 176) for k in range(8) for z in (56, 65)], *[box(18, h, z, 192, h + 3, z + 3, "gray") for h in (146, 156) for z in (56, 65)], *[box(26 + 13 * k, 146, 56.6, 27.6 + 13 * k, 159, 67.4, "gray") for k in range(13)],
        *[drum("y", (x, 0, 62), 3 - .7 * (k % 2), (118 + 3.4 * k, 121.4 + 3.4 * k), "brick", sides=12) for x in PHASES for k in range(8)], *[box(x - 2, 114, 60, x + 2, 118, 64, "bright") for x in PHASES], *[drum("z", (x, 115, 0), 1.1, (62, 80), "bright", sides=8) for x in PHASES],
        # breakers, each on two legs, and the cable trench feeding them
        *[box(x + s - 1.6, 1, 38, x + s + 1.6, 30, 42, "gray") for x in PHASES for s in (-7, 7)], *[box(x - 10, 30, 35, x + 10, 36, 45, "white") for x in PHASES], *[s for x in PHASES for s in bushing(x, 40, 36, 66, 3.6, "brick", step=3.4)], *[box(x - 4, 66, 37, x + 4, 70, 43, "bright") for x in PHASES],
        box(40, 1, 46, 168, 3, 52, "graphite"), *[box(x - 5, 1, 44, x + 5, 20, 52, "light") for x in PHASES], *[box(x - 3, 11, 43.4, x + 3, 16, 44.1, "cyan", glow=True) for x in PHASES],
        *desk(96), *rail(14, 90, 24, 1), *rail(116, 194, 24, 1),
    ]
    arm = lambda x, *turn, when: group([box(x - 1.4, 70, 38.6, x + 1.4, 113, 41.4, "copper", turn=("x", 26, (x, 70, 40))), box(x - 5, 111, 39, x + 5, 113, 41, "bright", turn=("x", 26, (x, 70, 40)))], *turn, when=when)
    arms = []
    for k, x in enumerate(PHASES):
        # closed on the line while power flows, folded towards the front once it is cut
        arms += [arm(x, when=RUN), arm(x, swing("x", (x, 70, 40), curve(1, [(0, -72), (1, -72)])), when=["idle", "fault"]), corona(x, 114, 61, 2.4, 3, k)]
    return rig((13, 10, 5), group(still), arms, [bead(x, 115, 62, 14, .6 * k) for k, x in enumerate(PHASES)], lamp(28, 159, 61), lamp(182, 159, 61))


TUBES = (56, 80, 104)


def gas_breakers():
    """Three sealed tubes over a walkway, switch towers under them and feeders rising at the back. 10 x 9 x 12."""
    towers = (30, 78, 126)
    still = [
        box(0, 0, 0, 160, 1.4, 192, "white"), box(0, 1.4, 14, 160, 1.7, 15.4, "cyan", glow=True),
        *[drum("x", (0, 74, z), 9, (4, 160), "bright", "white", sides=24) for z in TUBES], *[drum("x", (0, 74, z), 11, (x, x + 3), "white", sides=24) for z in TUBES for x in (4, 52, 100, 148)], *[drum("x", (0, 74, z), 9.4, (x, x + 1.6), "cyan", sides=24, glow=True) for z in TUBES for x in (28, 76, 124)],
        *[drum("y", (x, 0, z), 7.6, (12, 66), "white", sides=20) for x in towers for z in TUBES], *[drum("y", (x, 0, z), 9, (h, h + 3), "gray", sides=20) for x in towers for z in TUBES for h in (12, 38)], *[box(x - 12, 1.4, 46, x + 12, 12, 114, "graphite") for x in towers],
        *[drum("y", (x, 0, 150), 7, (1.4, 100), "bright", sides=20) for x in towers], *[drum("y", (x, 0, 150), 9, (h, h + 3), "white", sides=20) for x in towers for h in (30, 66, 97)], *[drum("z", (x, 90, 0), 6, (TUBES[k], 150), "bright", sides=18) for k, x in enumerate(towers)], *[drum("y", (x, 0, TUBES[k]), 6, (80, 92), "bright", sides=18) for k, x in enumerate(towers)], *[s for x in towers for s in bushing(x, 150, 100, 140, 5, "white", "cyan", step=4)],
        # relay wall, desk, rails
        *cabinet(6, 1.4, 164, 154, 52, 184), *[box(12 + 36 * k, 26, 163.4, 38 + 36 * k, 42, 164.1, "screen", glow=True) for k in range(4)], *desk(80), *rail(8, 74, 26, 1.4), *rail(100, 152, 26, 1.4),
    ]
    flow = [group([drum("x", (0, 74, z), 9.8, (6, 12), "cyan", sides=24, glow=True)], slide((1, 0, 0), curve(2.4, [(0, 0), (2.4, 146)], phase=.8 * k + 1.2 * n)), when=RUN) for k, z in enumerate(TUBES) for n in range(2)]
    # contacts inside each tower: a marker that sits high while closed, low while open
    marks = [group([box(x - 2, h, z - 8.4, x + 2, h + 4, z - 7.2, t, glow=True)], when=w) for x in towers for z in TUBES for h, t, w in ((54, "cyan", RUN), (22, "red", ["idle", "fault"]))]
    robot = group([box(12, 1.8, 30, 28, 9, 40, "white"), box(14, 9, 32, 26, 12, 38, "graphite"), box(19, 12, 34, 21, 30, 36, "gray"), box(16, 30, 32, 24, 36, 38, "white"), box(17, 32, 31.4, 23, 34.6, 32.1, "cyan", glow=True)], slide((1, 0, 0), curve(24, [(0, 0), (4, 0), (10, 118), (14, 118), (20, 0), (24, 0)], ease=True)))
    return rig((10, 9, 12), group(still), flow, marks, robot, lamp(14, 52, 174))


def gas_core():
    """The round core the tubes end in: polished rings on a plinth, a fan crown turning on top. 7 x 9 x 12."""
    core = (56, 0, 112)
    at = lambda k: (core[0] + 44 * math.cos(math.tau * (k + .5) / 6), core[2] + 44 * math.sin(math.tau * (k + .5) / 6))
    still = [
        box(0, 0, 0, 112, 1.4, 192, "white"), box(0, 1.4, 14, 112, 1.7, 15.4, "cyan", glow=True),
        *[drum("x", (0, 74, z), 9, (0, 46), "bright", "white", sides=24) for z in TUBES], *[drum("x", (0, 74, z), 11, (0, 3), "white", sides=24) for z in TUBES],
        drum("y", core, 46, (1.4, 10), "graphite", sides=36), drum("y", core, 40, (10, 16), "white", sides=36), drum("y", core, 28, (16, 98), "white", sides=32), *[drum("y", core, 33, (h, h + 7), "copper", sides=32) for h in (24, 40, 72, 88)], *[drum("y", core, 34, (h, h + 1.6), "cyan", sides=32, glow=True) for h in (34, 66, 83)], drum("y", core, 38, (98, 106), "white", sides=36), drum("y", core, 30, (106, 110), "graphite", sides=36),
        *[box(at(k)[0] - 4, 10, at(k)[1] - 4, at(k)[0] + 4, 102, at(k)[1] + 4, "white") for k in range(6)],
        *cabinet(12, 1.4, 170, 100, 44, 188), *desk(48), *rail(4, 42, 26, 1.4), *rail(70, 108, 26, 1.4),
    ]
    halo = [group([drum("y", core, 36, (112, 115), "cyan", hollow=33, sides=36, glow=True)], slide((0, -1, 0), curve(3, [(0, 0), (3, 94)], phase=p)), when=RUN) for p in (0, 1.5)]
    top = group([drum("y", core, 12, (110, 120), "bright", sides=20), *[box(core[0] + 6, 112, core[2] - 3, core[0] + 30, 116, core[2] + 3, "gray", turn=("y", 60 * k, core)) for k in range(6)]], spin("y", core, 6))
    return rig((7, 9, 12), group(still), halo, top, lamp(20, 44, 178))


def cold_station():
    """Helium refrigeration: a compressor train, a tall cold box with turbines on its face, two flasks and frosted lines. 9 x 9 x 7."""
    flasks = (22, 58)
    still = [
        box(0, 0, 0, 144, 1.6, 112, "graphite"), box(0, 1.6, 14, 144, 2, 15.4, "violet"),
        # cold box on its skid
        box(84, 1.6, 40, 140, 8, 104, "gray"), box(88, 8, 44, 136, 126, 100, "white"), *[box(87, h, 43, 137, h + 3, 101, "bright") for h in (36, 66, 96)], box(86, 126, 42, 138, 131, 102, "graphite"), *[box(x, 8, 43.2, x + 2.4, 126, 100.8, "gray") for x in (87.4, 134.2)], box(94, 104, 43.2, 130, 118, 44, "graphite"), box(96, 106, 42.8, 128, 116, 43.4, "violet", glow=True),
        *[drum("z", (112, h, 0), 13, (40, 44), "graphite", "gray", sides=24, hollow=10.6) for h in (22, 52, 82)],
        # flasks on legs
        *[drum("y", (x, 0, 86), 15, (14, 92), "white", sides=28) for x in flasks], *[drum("y", (x, 0, 86), 15.6, (h, h + 2), "cyan", sides=28) for x in flasks for h in (26, 78)], *[drum("y", (x, 0, 86), r, (h, h + 4), "white", sides=24) for x in flasks for r, h in ((12, 92), (7, 96), (12, 10))], *[box(x + a - 2, 1.6, 86 + c - 2, x + a + 2, 16, 86 + c + 2, "gray") for x in flasks for a in (-9, 9) for c in (-9, 9)],
        # insulated lines over the top into the cold box
        *[drum("y", (x, 0, 86), 3.2, (98, 112), "bright", sides=14) for x in flasks], drum("x", (0, 112, 86), 4, (18, 90), "bright", "white", sides=16), *[drum("x", (0, 112, 86), 5, (x, x + 2), "violet", sides=16) for x in (18, 40, 76)], drum("y", (124, 0, 88), 5, (131, 141), "bright", "violet", sides=16), drum("y", (100, 0, 88), 5, (131, 141), "bright", "violet", sides=16), box(97, 139, 85, 127, 143, 91, "white"),
        # compressor train along the front
        *[box(6, 1.6, z, 80, 9, z + 4, "gray") for z in (36, 54)], drum("x", (0, 22, 47), 12, (8, 36), "white", "gray", sides=22), *[drum("x", (0, 22, 47), 12.8, (x, x + 2.4), "graphite", sides=22) for x in (8, 33.6)], drum("x", (0, 22, 47), 11, (52, 78), "green", "graphite", sides=22), *[box(54 + 4 * k, 9, 35.6, 55.6 + 4 * k, 35, 58.4, "green") for k in range(6)], box(38, 9, 40, 50, 14, 54, "graphite"),
        drum("y", (22, 0, 47), 3, (33, 60), "bright", sides=14), drum("z", (22, 60, 0), 3, (47, 72), "bright", sides=14),
        *desk(64), *rail(6, 60, 26, 1.6), *rail(84, 138, 26, 1.6),
    ]
    shaft = group([drum("x", (0, 22, 47), 3, (36, 52), "bright", sides=10), drum("x", (0, 22, 47), 7, (42, 46), "copper", sides=12), *[box(41, 21, 40, 47, 23, 54, "bright", turn=("x", 90 * k, (44, 22, 47))) for k in range(2)]], spin("x", (44, 22, 47), .9))
    turbines = [group([drum("z", (112, h, 0), 3, (38, 43), "bright", sides=12), *[box(104 - 1, h - 1.2, 40.4, 121, h + 1.2, 42.4, "bright", turn=("z", 30 * k, (112, h, 41))) for k in range(6)]], spin("z", (112, h, 41), p)) for h, p in ((22, .5), (52, .7), (82, .9))]
    gleam = [pulse([box(94 + 9 * k, 106.6, 42.4, 100 + 9 * k, 115.4, 42.9, "cyan", glow=True)], (97 + 9 * k, 111, 42.6), 1.6, .4 * k, .15) for k in range(4)]
    frost = [group([drum("x", (0, 112, 86), 4.5, (20, 24), "cyan", sides=16, glow=True)], slide((1, 0, 0), curve(2, [(0, 0), (2, 62)], phase=p)), when=RUN) for p in (0, 1)]
    return rig((9, 9, 7), group(still), shaft, turbines, gleam, frost, puffs((58, 101, 80), 16, 3, 3, 2.2, "puff", (-4, -5)), lamp(132, 131, 48))


def ring_transformer():
    """A levitated superconducting ring: two halos of coil float round a violet column between pylons. 19 x 17 x 19."""
    c, w = (152, 0, 152), 304
    at = lambda r, deg: (c[0] + r * math.cos(math.radians(deg)), c[2] + r * math.sin(math.radians(deg)))
    still = [box(0, 0, 0, w, 1.6, w, "graphite"), box(0, 1.6, 14, w, 2, 15.4, "violet"), drum("y", c, 118, (1.6, 6), "white", sides=48), drum("y", c, 110, (6, 7), "cyan", hollow=106, sides=48, glow=True), drum("y", c, 60, (6, 16), "white", sides=40), drum("y", c, 44, (16, 28), "graphite", sides=36), drum("y", c, 30, (28, 34), "bright", sides=32), drum("y", c, 46, (246, 258), "graphite", sides=36), drum("y", c, 30, (238, 246), "bright", sides=32), drum("y", c, 60, (258, 264), "white", sides=40)]
    for k in range(4):
        x, z = at(134, 45 + 90 * k)
        still += [box(x - 14, 1.6, z - 14, x + 14, 14, z + 14, "white"), box(x - 9, 14, z - 9, x + 9, 236, z + 9, "white"), box(x - 10, 60, z - 10, x + 10, 63, z + 10, "cyan", glow=True), box(x - 10, 180, z - 10, x + 10, 183, z + 10, "cyan", glow=True), box(x - 12, 236, z - 12, x + 12, 252, z + 12, "graphite"), box(c[0] + 50, 252, c[2] - 6, c[0] + 146, 260, c[2] + 6, "white", turn=("y", 45 + 90 * k, c))]
        for h in (92, 150):
            still.append(box(c[0] + 104, h - 6, c[2] - 9, c[0] + 128, h + 6, c[2] + 9, "copper", turn=("y", 45 + 90 * k, c)))
    still += [*desk(144), *rail(20, 136, 26, 1.6), *rail(168, 284, 26, 1.6)]
    column = group([drum("y", c, 15, (34, 238), "violet", sides=24, glow=True)], swell((c[0], 136, c[2]), curve(2, [(0, 1), (1, 1), (2, 1)])), when=RUN)
    cold = group([drum("y", c, 13, (34, 238), "gray", sides=24)])
    rings = []
    for h, r, p, way in ((92, 94, 16, 1), (150, 80, 11, -1)):
        hang = slide((0, 1, 0), curve(6, [(0, -2), (3, 2), (6, -2)], ease=True, phase=h / 40))
        coil = [drum("y", c, r, (h - 11, h + 11), "white", hollow=r - 14, sides=48), drum("y", c, r + 1, (h - 7, h - 2), "copper", hollow=r - 15, sides=48), drum("y", c, r + 1, (h + 2, h + 7), "copper", hollow=r - 15, sides=48), *[box(c[0] + r - 18, h - 14, c[2] - 7, c[0] + r + 4, h + 14, c[2] + 7, "graphite", turn=("y", 30 * k, c)) for k in range(12)], *[box(c[0] + r + 3.4, h - 1, c[2] - 5, c[0] + r + 4.4, h + 1, c[2] + 5, "cyan", turn=("y", 30 * k, c), glow=True) for k in range(12)]]
        rings.append(group(coil, spin("y", c, p * way), hang))
    waves = [group([drum("y", c, 26, (36, 40), "cyan", hollow=20, sides=32, glow=True)], slide((0, 1, 0), curve(2.4, [(0, 0), (2.4, 196)], phase=.8 * k)), when=RUN) for k in range(3)]
    links = []
    for k in range(4):
        for n, h in enumerate((92, 150)):
            r = 96 if n == 0 else 82
            links.append(group([box(c[0] + r, h - 1.6, c[2] - 1.6, c[0] + 106, h + 1.6, c[2] + 1.6, "cyan", turn=("y", 45 + 90 * k, c), glow=True)], swell((*at(104, 45 + 90 * k)[:1], h, at(104, 45 + 90 * k)[1]), curve(1.6, [(0, 1), (.2, .3), (.4, 1), (.7, 0), (1.4, 0), (1.6, 1)], phase=.4 * k + .2 * n)), when=RUN))
    return rig((19, 17, 19), group(still), cold, column, rings, waves, links, lamp(c[0], 264, c[2]))


RIGS = {f.__name__: f for f in (yard_transformer, breaker_bay, gas_breakers, gas_core, ring_transformer, cold_station)}
BLOCKS = {"transformer_t5": "yard_transformer", "transformer_t6": "gas_core", "transformer_t7": "ring_transformer", **{k: k for k in ("breaker_bay", "gas_breakers", "cold_station")}}
