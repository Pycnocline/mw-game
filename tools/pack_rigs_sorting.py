"""Full-size sorting plants of the information age: the ring magnet and the recycling line.
One block is about a metre."""
from pack_rig_kit import box, curve, drum, gear, group, lamp, puffs, rig, slide, spin, swell
from pack_rigs_chip import cabinet
from pack_rigs_heavy import desk
from pack_rigs_process import falling
from pack_rigs_works import rail
from pack_rigs_yard import drops

RUN = ["run"]


def ring_magnet():
    """A wheel eight metres across carries iron out of a magnet's jaws and is hosed clean at the top. 13 x 10 x 8."""
    turn, y, z = 16.0, 84, 72
    at = (104, y, z)
    ring = lambda r, hole, a, b, tex, cap=None: drum("z", at, r, (a, b), tex, cap, hollow=hole, sides=40)
    cups = [box(104 - 3.4, y + 48, z - 11, 104 + 3.4, y + 60, z + 11, "steel_rivet", turn=("z", 10 * k, at)) for k in range(36)]
    spokes = [box(104 - 2.4, y, z - 3, 104 + 2.4, y + 48, z + 3, "green_rivet", turn=("z", 45 * k, at)) for k in range(8)]
    wheel_ = group([ring(48, 44, z - 12, z + 12, "green", "green_rivet"), ring(62, 59.6, z - 12, z - 10, "bright"), ring(62, 59.6, z + 10, z + 12, "bright"), *cups, *spokes, ring(12, 0, z - 14, z + 14, "brass"), ring(5, 0, 30, 114, "bright"), *gear("z", at, 61, (z + 13, z + 19), "brass", 72, 2.4)[1:], ring(61, 54, z + 13, z + 19, "brass")], spin("z", at, turn))
    small = (174, y + 14, z + 16)
    pinion = group([*gear("z", small, 7, (z + 13, z + 19), "steel", 10, 2.2), drum("z", small, 3, (z + 10, 118), "bright", sides=12)], spin("z", small, -turn / 8))
    still = [
        box(0, 0, 0, 208, 1, 128, "gray"), box(0, 1, 19, 208, 1.3, 21, "hazard"),
        # the magnet: red jaws before and behind the wheel, copper coils round them
        *[box(48, 1, a, 160, 50, a + 20, "red") for a in (36, 88)], *[box(40, 14, a, 168, 38, a + 14, "coil") for a in (39, 91)], *[box(48, h, 35.4, 160, h + 3, 36.2, "cast_rivet") for h in (1, 46)], box(48, 1, 56, 160, 10, 88, "cast"), *[box(60 + 28 * k, 40, 34.8, 72 + 28 * k, 45, 35.6, "cyan", glow=True) for k in range(4)],
        # bearing frames
        *[box(99, 50, a, 109, y - 6, a + 10, "green_rivet") for a in (42, 92)], *[box(95, y - 8, a - 1, 113, y + 8, a + 11, "green") for a in (42, 92)],
        # portal with the hose main over the wheel
        *[box(a, 1, b, a + 8, 154, b + 8, "white") for a in (18, 184) for b in (42, 116)], box(18, 150, 42, 192, 160, 50, "white"), box(18, 150, 116, 192, 160, 124, "white"), *[box(a, 150, 42, a + 8, 158, 124, "white") for a in (18, 100, 184)], box(18, 153, 41.4, 192, 155, 42.2, "cyan", glow=True),
        drum("x", (0, 154, z), 3, (20, 190), "copper", sides=12), *[drum("y", (a, 0, z), 3, (149, 155), "brass", sides=10) for a in (86, 98, 110, 122)],
        # launder that takes the washed-off iron to the west side
        box(30, 112, 46, 138, 115, 59, "steel", turn=("z", 7, (138, 112, 0))), box(30, 115, 45, 138, 121, 47, "steel", turn=("z", 7, (138, 112, 0))), drum("y", (26, 0, 54), 6, (30, 102), "steel", sides=14), box(8, 1, 34, 42, 30, 74, "steel_rivet"), box(10, 29, 36, 40, 32, 72, "ore"),
        # feed tank on the east
        box(166, 1, 40, 206, 44, 84, "white"), box(168, 43, 42, 204, 46, 82, "slurry"), drum("x", (0, 60, z), 4, (150, 186), "bright", sides=12), drum("y", (186, 0, z), 4, (40, 64), "bright", sides=12), box(160, 88, 98, 198, 108, 118, "gray"), drum("z", small, 9, (100, 126), "vent", "green", sides=18), box(168, 1, 98, 182, 88, 114, "gray"),
        *cabinet(2, 1, 92, 50, 62, 127), box(8, 34, 91.4, 26, 50, 92.1, "screen", glow=True), *desk(96), *rail(2, 90, 24, 1), *rail(118, 206, 24, 1), *cabinet(182, 1, 4, 206, 40, 18), box(204, 1, 118, 208, 30, 128, "graphite"),
    ]
    washed = [g for k, x in enumerate((90, 100, 110, 118)) for g in falling((x, 142, 60), [(0, 0, 0, 0), (.7, 0, -21, -7), (3, 26 - x + 4, -30 + (x - 90) * .04, -7), (3.8, 26 - x, -38, -6)], 3, 3.8, 1.8, "ore")]
    hose = [g for x in (86, 98, 110, 122) for g in drops((x, 149, z), 14, 4, .7, 1.2)]
    tail = [g for k in range(3) for g in falling((160 - 6 * k, 58, 40), [(0, 0, 0, 0), (1.2, 0, -44, -6), (1.4, 0, -55, -8)], 2, 1.4, 1.4, "slurry")]
    hum = [group([box(56 + 30 * k, 50, 45, 62 + 30 * k, 50.8, 51, "cyan", glow=True)], swell((59 + 30 * k, 50, 48), curve(1.6, [(0, .3), (.8, 1), (1.6, .3)], phase=.4 * k)), when=RUN) for k in range(4)]
    return rig((13, 10, 8), group(still), wheel_, pinion, washed, hose, tail, hum, lamp(188, 160, 46))


def recycling_line():
    """Scrap climbs a belt into the shredder; magnets and rotors sort the pieces into four bays. 22 x 9 x 9."""
    belt, mid = 48, 78  # height and line of the sorting belt
    bays = ((196, "steel"), (236, "copper"), (276, "ingot"), (316, "red"))
    rise = ("z", 39.6, (8, 20, 0))
    still = [
        box(0, 0, 0, 352, 1, 144, "gray"), box(0, 1, 17, 352, 1.3, 19, "hazard"),
        # climbing belt
        box(8, 15, 58, 128, 19, 98, "belt", turn=rise), *[box(6, 14, b, 130, 26, b + 3, "green_rivet", turn=rise) for b in (55, 98)], *[box(a, 1, b, a + 4, h, b + 4, "gray") for a, h in ((34, 34), (62, 58), (84, 76)) for b in (54, 99)], box(0, 1, 52, 26, 12, 104, "steel_rivet"), *[box(0, 12, b, 22, 30, b + 2, "steel_rivet") for b in (52, 102)], box(0, 12, 54, 2, 30, 102, "steel_rivet"),
        # shredder tower: frame, body with an open window, hood
        *[box(a, 1, b, a + 8, 96, b + 8, "green_rivet") for a in (104, 156) for b in (46, 102)], box(104, 40, 54, 164, 48, 102, "steel_rivet"), box(104, 48, 96, 164, 96, 104, "steel_rivet"), box(160, 60, 54, 164, 96, 96, "steel_rivet"), box(112, 84, 47, 156, 96, 52, "white"), box(112, 84.6, 46.4, 156, 86.4, 47.2, "cyan", glow=True), box(112, 48, 47, 156, 54, 52, "hazard"),
        box(104, 96, 46, 164, 100, 110, "green"), *[box(a, 100, 50, a + 4, 128, 106, "white") for a in (160,)], *[box(120, 100, b, 164, 128, b + 4, "white") for b in (50, 102)], box(120, 128, 50, 164, 132, 106, "graphite"), *[drum("z", (a, 68, 0), 9, (104, 126), "vent", "green", sides=18) for a in (122, 146)], box(110, 1, 110, 158, 58, 128, "gray"),
        # dust cyclone behind it
        drum("y", (190, 0, 124), 16, (84, 132), "white", "graphite", sides=22), *[drum("y", (190, 0, 124), 16 - 3 * k, (84 - 9 * k, 93 - 9 * k), "white", sides=22) for k in range(1, 5)], drum("y", (190, 0, 124), 5, (132, 144), "bright", sides=14), drum("x", (0, 122, 116), 6, (150, 178), "bright", sides=14), *[box(a, 1, b, a + 3, 90, b + 3, "gray") for a in (174, 203) for b in (109, 137)], box(180, 1, 114, 200, 40, 134, "canvas"),
        # sorting belt
        box(150, belt - 2, 62, 344, belt, 94, "belt"), *[box(150, belt - 7, b, 346, belt + 4, b + 3, "white") for b in (59, 94)], box(150, belt - 4, 58.4, 346, belt - 2.4, 59.2, "cyan", glow=True), *[box(a, 1, b, a + 4, belt - 7, b + 4, "gray") for a in (172, 214, 254, 294, 334) for b in (60, 92)],
        # four stations over the belt, each with a portal
        *[box(x - 17, 1, 99, x + 17, 86, 106, "white") for x, _ in bays], *[box(x - 14, 66, 98.4, x + 14, 82, 99.1, "screen", glow=True) for x, _ in bays], *[box(x - 15, 82, 56, x + 15, 90, 106, "gray") for x, _ in bays], *[box(x - 12, 90, 66, x + 12, 96, 96, "graphite") for x, _ in bays],
        box(184, 66, 60, 208, 82, 96, "red"), *[box(183, h, 59.4, 209, h + 4, 60.4, "coil") for h in (68, 75)],
        *[box(x - 12, 74, 60, x + 12, 82, 96, "white") for x, _ in bays[1:]], *[box(x - 10, 73, 64, x + 10, 74.4, 92, "cyan", glow=True) for x, _ in bays[1:]],
        # control room on the back wall and the lights
        *cabinet(216, 1, 116, 344, 60, 143), *[box(a, 28, 115.4, a + 20, 46, 116.1, "screen", glow=True) for a in (224, 252, 280, 312)], box(340, 1, 132, 352, 60, 144, "graphite"), *desk(176), *rail(2, 172, 22, 1), *rail(196, 350, 22, 1), box(346, 1, 56, 352, 56, 100, "green_rivet"),
    ]
    heaps = []
    for n, (x, tex) in enumerate(bays):
        still += [*[box(a, 1, 26, a + 3, 24, 56, "stone") for a in (x - 19, x + 16)], box(x - 16, 34, 44, x + 16, 36, 62, "bright", turn=("x", -32, (0, 36, 60)))]
        for k in range(16):
            a, b, h = x - 12 + 8 * (k % 4), 32 + 6 * (k // 4), 5 + (k * 7 % 5) * 1.6 + 1.6 * (k // 4)
            still.append(box(a - 4.4, 1, b - 3.6, a + 4.4, h, b + 3.6, tex, turn=("y", 23 * k % 40 - 20, (a, 0, b))))
        stop = 1.0 + .9 * n
        run = x - 160 + 2
        heaps += falling((160, belt + 2, mid), [(0, 0, 0, 0), (stop, run, 0, 0), (stop + .5, run, 4 if n == 0 else 2, -20), (stop + 1.2, run, -22, -34), (stop + 1.4, run, -30, -38)], 4 + n, stop + 1.4, 2.2, tex)
    rotors = []
    for k, (x, side) in enumerate(((122, 1), (146, -1))):
        at = (x, 68, 0)
        solids = [drum("z", at, 6, (53, 105), "bright", sides=14)]
        for n in range(6):
            b = 54 + 8 * n + 4 * k
            if b < 94:
                solids += [drum("z", at, 10, (b, b + 4), "steel", "cast", sides=18), *[box(x - 2, 68 + 8, b, x + 3, 68 + 13.4, b + 4, "bright", turn=("z", 90 * j + 20 * n, at)) for j in range(4)]]
        rotors.append(group(solids, spin("z", at, -side * 3)))
    fans = [group([drum("x", (0, belt - 1, mid), 4, (344, 346), "graphite", sides=14)], spin("x", (0, belt - 1, mid), 2))]
    junk = []
    for n in range(8):
        w, h, d, tex = ((7, 5, 8, "red"), (5, 6, 6, "white"), (8, 3, 9, "copper"), (5, 5, 5, "green"), (9, 4, 6, "steel"), (4, 7, 5, "brass"), (6, 5, 8, "cyan"), (7, 4, 7, "cast"))[n]
        c, period, phase = (12, 30, 70 + n * 7 % 17), 8.0, n
        tilt = box(12 - w, 30 - h, c[2] - d, 12 + w, 30 + h, c[2] + d, tex, turn=("z", 39.6 if n % 2 else 25, c))
        junk.append(group([tilt], swell(c, curve(period, [(0, 0), (.3, 1), (7, 1), (7.7, .25), (period, 0)], phase=phase)),
                          slide((1, 0, 0), curve(period, [(0, 0), (6, 102), (6.6, 118), (period, 122)], phase=phase)), slide((0, 1, 0), curve(period, [(0, 0), (6, 84), (6.6, 78), (7.6, 44), (period, 38)], phase=phase)), when=RUN))
    return rig((22, 9, 9), group(still), rotors, fans, junk, heaps, puffs((190, 144, 124), 16, 4, 4, 4, "puff", (4, 1)), puffs((134, 88, 76), 14, 3, 3, 3, "puff", (0, -4)), lamp(160, 132, 60))


RIGS = {f.__name__: f for f in (ring_magnet, recycling_line)}
BLOCKS = {"separator_t5": "ring_magnet", "separator_t6": "ring_magnet", "recycler_t5": "recycling_line"}
CELLS = "spun"
