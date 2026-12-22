"""Power that fills more than a block: an accumulator rack, and transformers from a riveted steam-age
tank to a full-size switchyard bay, a gas-insulated station and a floating superconducting ring."""
import math

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, slide, spin, swell, swing
from pack_rigs_chip import cabinet
from pack_rigs_heavy import desk
from pack_rigs_power import bushing, pulse
from pack_rigs_works import rail

RUN = ["run"]


def fan(axis, at, radius, face, period, blades=5):
    """A caged cooling fan: the ring stays, the blades turn. `face` is its place along `axis`."""
    i = "xyz".index(axis)
    across = [k for k in range(3) if k != i]
    lo, hi = [0, 0, 0], [0, 0, 0]
    lo[i], hi[i] = face + .4, face + 1
    lo[across[0]], hi[across[0]] = at[across[0]], at[across[0]] + radius * .86
    lo[across[1]], hi[across[1]] = at[across[1]] - radius * .2, at[across[1]] + radius * .2
    ring = group([drum(axis, at, radius, (face, face + 1.6), "graphite", hollow=radius * .88, sides=18)])
    vanes = group([drum(axis, at, radius * .24, (face, face + 1.6), "gray", sides=8), *[box(*lo, *hi, "bright", turn=(axis, 360 / blades * k, at)) for k in range(blades)]], spin(axis, at, period))
    return [ring, vanes]


def fins(x0, x1, y0, y1, z0, z1, step, tex, wide=.8):
    """A radiator: plates side by side along x between two headers."""
    n = int((x1 - x0) / step)
    return [*[box(x0 + step * k, y0, z0, x0 + step * k + wide, y1, z1, tex) for k in range(n)], *[box(x0 - .4, y, z0 + (z1 - z0) * .3, x1 + .2, y + 1.6, z0 + (z1 - z0) * .7, "cast") for y in (y0 + .6, y1 - 2.2)]]


def corona(x, y, z, size, period, phase=0):
    """A short crackle at a live terminal."""
    keys = [(0, 1), (.06, .1), (.14, 1), (.22, 0), (period - .02, 0), (period, 1)]
    return group([box(x - size, y - size, z - size, x + size, y + size, z + size, "cyan", glow=True)], swell((x, y, z), curve(period, keys, phase=phase)), when=RUN)


def accumulator_rack():
    """Two tiers of tall glass cells in a riveted frame, a knife switch thrown on the front board. 3 x 2 x 1."""
    still, glows = [box(0, 0, 1, 48, 1.6, 15.6, "cast_rivet"), box(16.5, 1.6, .8, 31.5, 28, 2.4, "darkwood"), *[box(x, 1.6, z, x + 1.8, 31, z + 1.8, "green_rivet") for x in (.2, 46) for z in (1.6, 13.4)], *[box(x, 1.6, 2.4, x + 1.2, 31, 4, "green_rivet") for x in (15.2, 31.6)], box(0, 15.2, 2, 48, 16.6, 15.4, "timber"), box(0, 30.6, 1.2, 48, 32, 15.6, "cast_rivet"), box(1.8, 1.6, 14.4, 46.2, 30.6, 15.2, "darkwood")], []
    for row, y in enumerate((1.6, 16.6)):
        for k in range(6):
            x = 2.4 + 5 * k + (13.6 if k > 2 else 0) - (0 if k < 3 else 1.4)
            still += [drum("y", (x + 2, 0, 9), 2.3, (y, y + 8), "water", "ceramic", sides=10), *[drum("y", (x + 2, 0, 9), 2.5, (y + h, y + h + .6), "brass", sides=10) for h in (.2, 7.8)], *[drum("y", (x + 1 + 2 * n, 0, 9), .5, (y + 8, y + 10.4), t, sides=6) for n, t in ((0, "copper"), (1, "bright"))], box(x + .6, y + 10.2, 8.6, x + 5.4, y + 10.9, 9.4, "copper")]
            glows.append(pulse([box(x + .8, y + 1.4, 6.2, x + 3.2, y + 7, 6.8, "cyan", glow=True)], (x + 2, y + 1.4, 6.5), 2.4, .3 * k + 1.2 * row, .12))
    still += [drum("z", (24, 23.6, 0), 2.8, (.2, .8), "gauge", sides=14), *[box(18, 5 + 3 * k, .2, 19.4, 6.4 + 3 * k, .8, "brass") for k in range(6)], *[box(x, 8, -.2, x + 1.2, 10, .8, "brass") for x in (20.4, 26.4)], *[box(x, 15, -.2, x + 1.2, 17, .8, "brass") for x in (20.4, 26.4)]]
    blade = group([box(20.6, 9, -.8, 21.4, 16.4, -.2, "copper"), box(26.6, 9, -.8, 27.4, 16.4, -.2, "copper"), box(20.6, 15.4, -1.4, 27.4, 16.4, -.8, "red"), box(23.4, 16, -1.6, 24.6, 19, -.6, "timber")], swing("x", (24, 9, 0), curve(1, [(0, 0), (1, 0)])))
    return rig((3, 2, 1), group(still), blade, glows, lamp(24, 27.6, 3))


def riveted_transformer():
    """A riveted oil tank with ribbed coolers on both ends and a row of tall porcelain. 2 x 3 x 2."""
    still = group([
        *[box(x, 0, 2, x + 3, 2.4, 30, "cast") for x in (6, 23)], *[drum("x", (0, 2, z), 2, (a, a + 2), "steel", sides=12) for a in (4, 26) for z in (6, 26)], box(6, 2.4, 6, 26, 24, 26, "green_rivet"), box(5, 23.4, 5, 27, 25.4, 27, "cast_rivet"), *[box(5.6, y, 5.6, 26.4, y + 1.2, 26.4, "brass") for y in (8, 16)],
        *[box(a, 5, 7 + 2.4 * k, a + 4, 21, 8 + 2.4 * k, "green") for a in (1.2, 26.8) for k in range(8)], *[drum("z", (a, h, 0), 1, (6.4, 25.6), "cast", sides=8) for a in (3.2, 28.8) for h in (5.4, 20.6)],
        *[s for x in (9, 16, 23) for s in bushing(x, 11, 25.4, 42, 2, step=2)], *[s for x in (10, 16, 22) for s in bushing(x, 21, 25.4, 32, 1.4, step=1.6)], box(8.4, 41.4, 10.2, 23.6, 42.4, 11.8, "copper"),
        drum("x", (0, 34, 26), 2.4, (4, 17), "green_rivet", "brass", sides=14), box(9, 25.4, 25, 11, 32, 27, "cast"), box(16.6, 26, 25.4, 17.4, 33.4, 26.2, "copper"), box(11, 10, 4.6, 21, 18, 6, "cast_rivet"), drum("z", (13.6, 14, 0), 2.4, (4, 4.8), "gauge", sides=14), *[box(18, 11.4 + 2 * k, 4, 20.4, 12.4 + 2 * k, 4.6, "brass") for k in range(3)],
    ])
    needle = group([box(13.3, 14, 3.6, 13.9, 16, 4, "red")], swing("z", (13.6, 14, 4), curve(1.8, [(0, -18), (.9, 14), (1.8, -18)], ease=True)), when=RUN)
    return rig((2, 3, 2), still, needle, [corona(x, 43, 11, 1, 1.5, .5 * k) for k, x in enumerate((9, 16, 23))], puffs((4, 34, 26), 3, 2, 2, 1, "puff", (-2, 0)), lamp(24, 25.4, 24.4))


def oil_transformer():
    """An electric-age power transformer: fin banks with fans, conservator, six bushings, a ladder. 6 x 5 x 4."""
    still = [
        box(0, 0, 0, 96, 2, 64, "gray"), box(0, 2, 0, 96, 2.4, 1.4, "hazard"), *[box(16, 2, z, 80, 5, z + 4, "graphite") for z in (18, 44)], box(20, 5, 16, 76, 44, 50, "green"), box(18, 43, 14, 78, 46, 52, "green_rivet"), *[box(x, 6, 15, x + 1.6, 43, 51, "green_rivet") for x in (29, 47.2, 65.4)], *[box(19.4, y, 15.4, 76.6, y + 1.6, 50.6, "green_rivet") for y in (10, 34)],
        *[s for a, b in ((3, 17), (79, 93)) for s in fins(a, b, 9, 40, 14, 50, 2, "gray")], *[drum("x", (0, h, 32), 1.6, (a, a + 6), "bright", sides=10) for a in (16, 76) for h in (12, 38)], *[box(a, 2, z, a + 2, 9, z + 2, "graphite") for a in (3, 14.6, 79, 91) for z in (16, 46)],
        *[s for x in (30, 48, 66) for s in bushing(x, 24, 46, 76, 3.2, "brick", step=2.6)], *[s for x in (32, 48, 64) for s in bushing(x, 42, 46, 60, 2.2, step=2)],
        drum("x", (0, 62, 56), 5, (54, 92), "green", "green_rivet", sides=18), *[box(x, 44, 52, x + 2, 58, 58, "green_rivet") for x in (58, 86)], box(57, 40, 46, 60, 44, 58, "green_rivet"), drum("x", (0, 62, 56), 5.3, (72, 73.4), "brass", sides=18), drum("y", (70, 0, 53), 1, (44, 58), "bright", sides=8), drum("x", (0, 62, 56), 2.4, (92, 92.6), "gauge", sides=12),
        *[box(x, 2, 51.4, x + 1, 46, 52.6, "brass") for x in (22, 29)], *[box(22, 5 + 4 * k, 51.6, 30, 5.8 + 4 * k, 52.4, "brass") for k in range(11)],
        *cabinet(50, 2, 4, 66, 30, 14, "green"), box(52, 18, 3.4, 64, 27, 4.1, "vent"), *[drum("z", (x, 14, 0), 1.6, (3.2, 4), "gauge", sides=12) for x in (54.4, 61.6)], *[drum("y", (x, 0, 12), 1, (2, 16), "graphite", sides=8) for x in (34, 38, 42)], *[box(x - 1, 14, 11, x + 1, 16, 17, "graphite") for x in (34, 38, 42)],
    ]
    fans = [f for a in (6.6, 13.4, 82.6, 89.4) for h in (16, 32) for f in fan("z", (a, h, 0), 3.2, 11.6, .5)]
    arcs = [corona(x, 77, 24, 1.3, 2.1, .7 * k) for k, x in enumerate((30, 48, 66))]
    beads = [pulse([box(x - .8, 46, 41, x + .8, 47, 43, "cyan", glow=True)], (x, 46.5, 42), 1, .33 * k) for k, x in enumerate((32, 48, 64))]
    return rig((6, 5, 4), group(still), fans, arcs, beads, lamp(26, 46, 46))


def switchyard_bay():
    """A grid transformer between fire walls, a gantry carrying three lines and arms that reach up to them. 13 x 10 x 11."""
    mid = 104
    phases = (64, 104, 144)
    still = [
        box(0, 0, 0, 208, 1, 176, "gray"), box(0, 1, 14, 208, 1.3, 16, "hazard"),
        # gravel pit, fire walls
        box(34, 1, 84, 174, 3, 172, "stone"), *[box(x, 1, 80, x + 10, 96, 174, "white") for x in (14, 184)], *[box(x, 96, 79, x + 12, 99, 175, "graphite") for x in (13, 183)], *[box(x, 40, 79.4, x + 10, 44, 80, "red") for x in (14, 184)],
        # tank
        *[box(44, 3, z, 164, 8, z + 6, "graphite") for z in (106, 144)], box(52, 8, 100, 156, 66, 156, "white"), box(49, 64, 97, 159, 69, 159, "gray"), *[box(x, 9, 98.6, x + 3, 64, 157.4, "gray") for x in (68, 90, 115, 137)], box(51, 14, 99, 157, 16.4, 157, "gray"), box(76, 26, 98, 132, 42, 99.6, "graphite"), box(78, 32, 97.4, 130, 33.4, 98.2, "cyan", glow=True),
        # cooler banks at both ends
        *[s for a, b in ((28, 46), (162, 180)) for s in fins(a, b, 14, 62, 102, 154, 3, "light", 1.4)], *[drum("x", (0, h, 128), 2.6, (a, a + 8), "bright", sides=12) for a in (45, 155) for h in (20, 57)],
        # conservator over the back edge
        drum("x", (0, 90, 160), 8, (62, 130), "white", "gray", sides=22), *[drum("x", (0, 90, 160), 8.4, (x, x + 2), "cyan", sides=22) for x in (72, 118)], *[box(x, 66, 152, x + 4, 84, 166, "gray") for x in (74, 112)], drum("y", (96, 0, 158), 1.6, (68, 84), "bright", sides=10),
        # high side bushings with grading rings, low side bushings
        *[s for x in phases for s in bushing(x, 116, 69, 122, 5, "brick", step=4)], *[drum("y", (x, 0, 116), 6.6, (116, 117.6), "bright", hollow=5.6, sides=20) for x in phases], *[s for x in (76, 92, 108, 124) for s in bushing(x, 142, 69, 84, 3, step=2.8)],
        # gantry
        *[box(x + a, 1, z, x + a + 3, 150, z + 3, "gray") for x in (22, 176) for a in (0, 9) for z in (56, 65)], *[box(x, 14 + 17 * k, z, x + 12, 15.6 + 17 * k, z + 3, "gray") for x in (22, 176) for k in range(8) for z in (56, 65)], *[box(18, h, z, 192, h + 3, z + 3, "gray") for h in (146, 156) for z in (56, 65)], *[box(26 + 13 * k, 146, 56.6, 27.6 + 13 * k, 159, 67.4, "gray") for k in range(13)],
        *[drum("y", (x, 0, 62), 3 - .7 * (k % 2), (118 + 3.4 * k, 121.4 + 3.4 * k), "brick", sides=12) for x in phases for k in range(8)], *[box(x - 2, 114, 60, x + 2, 118, 64, "bright") for x in phases],
        # the lines overhead, down to the bushings
        *[drum("z", (x, 115, 0), 1.1, (62, 117), "bright", sides=8) for x in phases],
        # circuit breakers in front, each on two legs
        *[box(x + s - 1.6, 1, 38, x + s + 1.6, 30, 42, "gray") for x in phases for s in (-7, 7)], *[box(x - 10, 30, 35, x + 10, 36, 45, "white") for x in phases], *[s for x in phases for s in bushing(x, 40, 36, 66, 3.6, "brick", step=3.4)], *[box(x - 4, 66, 37, x + 4, 70, 43, "bright") for x in phases],
        # control house on the east, desk and rails
        *cabinet(160, 1, 22, 204, 52, 50), box(166, 28, 21.4, 182, 42, 22.1, "screen", glow=True), box(162, 46, 21.4, 202, 47.4, 22.1, "cyan", glow=True), *desk(96), *rail(14, 90, 24, 1), *rail(116, 156, 24, 1),
    ]
    # breaker arms fold down between switching and stand up to the line while power flows
    arms = []
    for k, x in enumerate(phases):
        arms.append(group([box(x - 1.4, 70, 38.6, x + 1.4, 113, 41.4, "copper", turn=("x", 26, (x, 70, 40))), box(x - 5, 111, 39, x + 5, 113, 41, "bright", turn=("x", 26, (x, 70, 40)))]))
        arms.append(corona(x, 114, 61, 2.4, 3, k))
    fans = [f for a in (37, 171) for h in (26, 48) for f in fan("z", (a, h, 0), 9, 99, .7, 6)]
    flow = [group([box(x - 1.6, 113.4, 64, x + 1.6, 116.6, 68, "cyan", glow=True)], slide((0, 0, 1), curve(1.8, [(0, 0), (1.8, 46)], phase=.6 * k)), swell((x, 115, 66), curve(1.8, [(0, 0), (.3, 1), (1.5, 1), (1.8, 0)], phase=.6 * k)), when=RUN) for k, x in enumerate(phases)]
    return rig((13, 10, 11), group(still), arms, fans, flow, lamp(mid, 45, 98), lamp(28, 159, 61), lamp(182, 159, 61))


def gas_station():
    """Gas-insulated switchgear of the intelligent age: three sealed tubes over a walkway into a round core. 17 x 9 x 12."""
    tubes, core = (56, 80, 104), (216, 0, 112)
    still = [
        box(0, 0, 0, 272, 1.4, 192, "white"), box(0, 1.4, 14, 272, 1.7, 15.4, "cyan", glow=True),
        *[drum("x", (0, 74, z), 9, (12, 206), "bright", "white", sides=24) for z in tubes], *[drum("x", (0, 74, z), 11, (x, x + 3), "white", sides=24) for z in tubes for x in (12, 60, 108, 156)], *[drum("x", (0, 74, z), 9.4, (x, x + 1.6), "cyan", sides=24, glow=True) for z in tubes for x in (36, 84, 132)],
        # switch towers under the tubes
        *[drum("y", (x, 0, z), 7.6, (14, 66), "white", sides=20) for x in (38, 86, 134) for z in tubes], *[drum("y", (x, 0, z), 9, (h, h + 3), "gray", sides=20) for x in (38, 86, 134) for z in tubes for h in (12, 38)], *[box(x - 12, 1.4, 46, x + 12, 12, 114, "graphite") for x in (38, 86, 134)],
        # feeders rising at the back
        *[drum("y", (x, 0, 150), 7, (1.4, 100), "bright", sides=20) for x in (38, 86, 134)], *[drum("y", (x, 0, 150), 9, (h, h + 3), "white", sides=20) for x in (38, 86, 134) for h in (30, 66, 97)], *[drum("z", (x, 90, 0), 6, (tubes[k], 150), "bright", sides=18) for k, x in enumerate((38, 86, 134))], *[drum("y", (x, 0, tubes[k]), 6, (80, 92), "bright", sides=18) for k, x in enumerate((38, 86, 134))], *[s for x in (38, 86, 134) for s in bushing(x, 150, 100, 140, 5, "white", "cyan", step=4)],
        # the core: a drum of polished rings on a plinth
        drum("y", core, 46, (1.4, 10), "graphite", sides=36), drum("y", core, 40, (10, 16), "white", sides=36), drum("y", core, 28, (16, 98), "white", sides=32), *[drum("y", core, 33, (h, h + 7), "copper", sides=32) for h in (24, 40, 72, 88)], *[drum("y", core, 34, (h, h + 1.6), "cyan", sides=32, glow=True) for h in (34, 66, 83)], drum("y", core, 38, (98, 106), "white", sides=36), drum("y", core, 30, (106, 110), "graphite", sides=36),
        *[box(core[0] - 4 + 44 * math.cos(math.tau * (k + .5) / 6), 10, core[2] - 4 + 44 * math.sin(math.tau * (k + .5) / 6), core[0] + 4 + 44 * math.cos(math.tau * (k + .5) / 6), 102, core[2] + 4 + 44 * math.sin(math.tau * (k + .5) / 6), "white") for k in range(6)],
        # control wall, desk, rails
        *cabinet(12, 1.4, 164, 168, 52, 184), *[box(20 + 36 * k, 26, 163.4, 46 + 36 * k, 42, 164.1, "screen", glow=True) for k in range(4)], *desk(128), *rail(8, 122, 26, 1.4), *rail(150, 264, 26, 1.4),
    ]
    flow = [group([drum("x", (0, 74, z), 9.8, (14, 20), "cyan", sides=24, glow=True)], slide((1, 0, 0), curve(2.4, [(0, 0), (2.4, 180)], phase=.8 * k + 1.2 * n)), when=RUN) for k, z in enumerate(tubes) for n in range(2)]
    halo = [group([drum("y", core, 36, (112, 115), "cyan", hollow=33, sides=36, glow=True)], slide((0, -1, 0), curve(3, [(0, 0), (3, 94)], phase=p)), when=RUN) for p in (0, 1.5)]
    top = group([drum("y", core, 12, (110, 120), "bright", sides=20), *[box(core[0] + 6, 112, core[2] - 3, core[0] + 30, 116, core[2] + 3, "gray", turn=("y", 60 * k, core)) for k in range(6)]], spin("y", core, 6))
    robot = group([box(20, 1.8, 30, 36, 9, 40, "white"), box(22, 9, 32, 34, 12, 38, "graphite"), box(27, 12, 34, 29, 30, 36, "gray"), box(24, 30, 32, 32, 36, 38, "white"), box(25, 32, 31.4, 31, 34.6, 32.1, "cyan", glow=True)], slide((1, 0, 0), curve(24, [(0, 0), (4, 0), (10, 118), (14, 118), (20, 0), (24, 0)], ease=True)))
    return rig((17, 9, 12), group(still), flow, halo, top, robot, lamp(20, 52, 174))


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


RIGS = {f.__name__: f for f in (accumulator_rack, riveted_transformer, oil_transformer, switchyard_bay, gas_station, ring_transformer)}
BLOCKS = {
    "battery_t3": "accumulator_rack", "transformer_t3": "riveted_transformer", "transformer_t4": "oil_transformer", "transformer_t5": "switchyard_bay", "transformer_t6": "gas_station", "transformer_t7": "ring_transformer",
}
