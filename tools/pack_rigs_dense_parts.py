"""What the heavy plant of pack_rigs_dense stands beside: the oil house and loader of the seed press, the
injector and canning line of the fuel ring, the pumps of the cooling hall, the engines and shakers of a drill."""
import math

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, slide, sparks, spin, swell, swing
from pack_rigs_bulk import riding
from pack_rigs_heavy import desk
from pack_rigs_power import pulse
from pack_rigs_works import rail

RUN = ["run"]


def _floor(w, d, tex="gray"):
    return [box(0, 0, 0, 16 * w, 1.6, 16 * d, tex), box(0, 1.6, 13, 16 * w, 2, 14.4, "hazard")]


def _pump(x, z, length, tex):
    """A motor along x with cooling ribs, its coupling and the pump it drives; returns the still parts and the shaft."""
    y = 14
    still = [box(x, 1.6, z - 8, x + length, 5, z + 8, "cast"), drum("x", (0, y, z), 8, (x + 2, x + length * .5), tex, "cast", sides=20), *[drum("x", (0, y, z), 8.8, (x + 5 + 4 * k, x + 6.4 + 4 * k), tex, sides=20) for k in range(int(length * .5 - 6) // 4)], box(x + 6, y + 7, z - 4, x + 16, y + 13, z + 4, "graphite"), drum("x", (0, y, z), 9, (x + length * .66, x + length * .9), "cast_rivet", "steel", sides=20), *[box(x + a * length, 5, z - 5, x + a * length + 4, y - 4, z + 5, "cast") for a in (.1, .4, .74)]]
    shaft = group([drum("x", (0, y, z), 2.6, (x + length * .5, x + length * .66), "bright", sides=8), drum("x", (0, y, z), 5, (x + length * .56, x + length * .6), "brass", sides=6)], spin("x", (0, y, z), .7))
    return still, shaft


def press_pump():
    """Oil house of the seed press: a bank of red accumulators, two pumps under a tank, a manifold. 6 x 7 x 7."""
    sets = [_pump(6, 34, 52, "green"), _pump(6, 58, 52, "green")]
    still = [
        *_floor(6, 7), *sets[0][0], *sets[1][0],
        # tank on legs over the pumps
        *[box(x, 1.6, z, x + 4, 40, z + 4, "gray") for x in (4, 56) for z in (22, 68)], drum("x", (0, 54, 47), 17, (2, 62), "white", "bright", sides=28), *[drum("x", (0, 54, 47), 17.8, (x, x + 3), "cast_rivet", sides=28) for x in (10, 50)], *[box(x, 38, 34, x + 5, 44, 60, "gray") for x in (9, 50)], drum("y", (32, 0, 47), 5, (70, 76), "cast_rivet", sides=16), *[drum("y", (x, 0, z), 2, (20, 40), "copper", sides=10) for x in (46,) for z in (34, 58)],
        # accumulators in a rack along the back and the right side
        *[drum("y", (x, 0, 98), 7, (4, 78), "red", "bright", sides=20) for x in range(12, 90, 17)], *[drum("y", (x, 0, 98), 3, (78, 88), "bright", sides=12) for x in range(12, 90, 17)], drum("x", (0, 90, 98), 3, (8, 88), "bright", sides=12), *[box(2, h, 89, 94, h + 3, 91, "cast_rivet") for h in (22, 58)], *[box(x, 1.6, 88, x + 3, 66, 92, "cast_rivet") for x in (2, 91)],
        *[drum("y", (84, 0, z), 7, (4, 60), "red", "bright", sides=20) for z in (40, 58, 76)], *[drum("y", (84, 0, z), 3, (60, 88), "bright", sides=12) for z in (40, 58, 76)], drum("z", (84, 88, 0), 3, (36, 98), "bright", sides=12), *[drum("z", (84, 70, 0), 3.4, (z - 2, z + 2), "gauge", sides=12) for z in (36,)],
        *desk(48), *rail(4, 44, 20, 1.6), *rail(68, 92, 20, 1.6),
    ]
    beat = [pulse([drum("y", (x, 0, 98), 7.6, (40, 44), "cyan", sides=20, glow=True)], (x, 42, 98), 3, .5 * k, .4) for k, x in enumerate(range(12, 90, 17))]
    return rig((6, 7, 7), group(still), sets[0][1], sets[1][1], beat, puffs((32, 77, 47), 12, 3, 2.4, 2.4, "puff"), lamp(48, 70, 47))


def seed_loader():
    """Ingots ride in on a belt, a small press squares them into a seed, an arm swings it to the big press. 8 x 5 x 7."""
    still = [
        *_floor(8, 7), box(4, 10, 60, 76, 15, 84, "graphite", up="belt"), *[box(4, 15, z, 76, 17, z + 1.4, "bright") for z in (59, 84)], *[box(x, 1.6, 62, x + 4, 10, 82, "gray") for x in (8, 38, 68)], *[drum("z", (x, 12.5, 0), 4, (59, 85), "steel", sides=12) for x in (5, 75)],
        # portal of the squaring press
        *[box(40, 1.6, z, 62, 58, z + 6, "white") for z in (50, 88)], box(38, 58, 48, 64, 74, 96, "white"), box(38, 62, 47.4, 64, 64, 48.1, "violet", glow=True), drum("y", (51, 0, 72), 9, (50, 60), "brass", sides=20), box(39, 74, 60, 63, 78, 84, "graphite"),
        # stock of ingots, stand of the arm, tray of finished seeds
        *[box(6 + 9 * i, 1.6 + 4 * h, 92 + (h % 2), 14 + 9 * i, 5 + 4 * h, 108, ("bright", "copper", "bright")[i]) for i in range(3) for h in range(4 + i % 2)], box(4, 1.6, 90, 34, 2.4, 110, "timber"), drum("y", (96, 0, 62), 10, (1.6, 8), "graphite", sides=20), box(82, 1.6, 90, 120, 12, 108, "graphite"), *[box(85 + 12 * k, 12, 94, 94 + 12 * k, 21, 103, "ore") for k in range(3)], box(82, 11, 89.4, 120, 12.4, 90.1, "violet", glow=True),
        *desk(64), *rail(4, 60, 20, 1.6), *rail(84, 124, 20, 1.6),
    ]
    ingots = riding(box(6, 15, 66, 14, 19, 78, "bright"), (10, 17, 72), (1, 0, 0), 38, 4, 5)
    ram = group([box(43, 34, 62, 59, 42, 82, "steel_rivet"), drum("y", (51, 0, 72), 5, (42, 60), "bright", sides=16)], slide((0, -1, 0), curve(4, [(0, 0), (1.2, 0), (1.6, 14), (2.2, 14), (3, 0), (4, 0)], ease=True)))
    seed = group([box(66, 15, 67, 75, 24, 77, "ore")], swell((70, 19, 72), curve(4, [(0, 0), (.2, 1), (1.4, 1), (1.5, 0), (4, 0)])), when=RUN)
    turn = swing("y", (96, 8, 62), curve(4, [(0, 0), (1, 0), (1.5, 0), (2.4, -150), (3, -150), (3.8, 0), (4, 0)], ease=True))
    arm = group([drum("y", (96, 0, 62), 7, (8, 20), "white", sides=18), box(91, 18, 58, 101, 48, 66, "white"), box(72, 44, 59, 99, 50, 65, "white"), box(70, 28, 59.6, 75, 46, 64.4, "graphite"), box(67, 25, 58, 78, 29, 66, "steel"), drum("z", (96, 47, 0), 5, (56, 68), "violet", sides=16)], turn)
    return rig((8, 5, 7), group(still), ingots, ram, seed, arm, sparks((51, 20, 72), 4, 1.6, 14, count=8, life=.5, up=6), lamp(51, 78, 54))


def ring_injector():
    """A straight accelerator: ringed tube on cradles, a white tank at its head, pulses run toward the ring. 10 x 5 x 5."""
    y, z = 40, 48
    still = [
        *_floor(10, 5, "white"), drum("x", (0, y, z), 7, (40, 160), "bright", sides=24), *[drum("x", (0, y, z), 14, (x, x + 7), "red" if k % 2 else "white", "copper", sides=24) for k, x in enumerate(range(48, 150, 15))], *[box(x + 1, 1.6, z - 6, x + 6, y - 12, z + 6, "gray") for x in range(48, 150, 15)], box(44, 1.6, z - 11, 158, 5, z + 11, "graphite"),
        # source tank with its collars
        drum("x", (0, y, z), 24, (6, 36), "white", "gray", sides=30), *[drum("x", (0, y, z), 25, (x, x + 3), "copper", sides=30) for x in (9, 30)], box(8, 1.6, z - 16, 34, 20, z + 16, "gray"), drum("y", (20, 0, z), 7, (62, 74), "gray", sides=18), drum("y", (20, 0, z), 8, (72, 75), "cast_rivet", sides=18),
        # wave guides from the cabinets at the back
        *[box(x + 1, 1.6, 68, x + 13, 34, 78, "graphite") for x in range(48, 150, 30)], *[box(x + 4, 20, 67.3, x + 10, 30, 68.1, "screen", glow=True) for x in range(48, 150, 30)], *[box(x + 5, 34, 70, x + 9, y + 3, 74, "copper") for x in range(48, 150, 30)], *[box(x + 5, y - 1, z + 12, x + 9, y + 3, 74, "copper") for x in range(48, 150, 30)],
        *desk(80), *rail(6, 74, 20, 1.6), *rail(102, 156, 20, 1.6),
    ]
    beam = [group([drum("x", (0, y, z), 14.8, (x + 2, x + 5), "cyan", sides=24, glow=True)], swell((x + 3.5, y, z), curve(1.4, [(0, .7), (.1, 1), (.4, .7), (1.4, .7)], phase=-.18 * k)), when=RUN) for k, x in enumerate(range(48, 150, 15))]
    ring = group([drum("x", (0, y, z), 25.6, (18, 21), "cyan", hollow=23, sides=30, glow=True)], when=RUN)
    return rig((10, 5, 5), group(still), beam, ring, puffs((20, 76, z), 3, 2, 2.4, 3, "puff"), lamp(34, 65, z))


def fuel_canner():
    """Glowing pellets drop into canisters on a turntable, a head screws the lids down, full cans line up. 8 x 5 x 6."""
    c = (44, 0, 56)
    still = [
        *_floor(8, 6, "white"), drum("y", c, 24, (1.6, 12), "graphite", sides=32), drum("y", c, 25, (10, 11.4), "cyan", hollow=23.4, sides=32, glow=True), box(38, 1.6, 82, 50, 58, 92, "gray"), box(38, 50, 50, 50, 60, 92, "white"), drum("y", c, 5, (60, 72), "copper", sides=16),
        # feed pipe, glove window, belt and racks of finished cans
        drum("x", (0, 66, 56), 4, (2, 42), "bright", sides=16), *[drum("x", (0, 66, 56), 5, (x, x + 3), "copper", sides=16) for x in (6, 24)], box(2, 1.6, 50, 10, 62, 62, "gray"), box(72, 10, 50, 124, 14, 62, "graphite", up="belt"), *[box(x, 1.6, 52, x + 4, 10, 60, "gray") for x in (76, 116)],
        *[box(x, 1.6, 76, x + 2, 46, 92, "gray") for x in (74, 122)], *[box(74, h, 76, 124, h + 2, 92, "white") for h in (4, 20, 36)], *[drum("y", (81 + 9 * k, 0, 84), 3.6, (h, h + 10), "white", "copper", sides=14) for k in range(5) for h in (6, 22, 38)], *[drum("y", (81 + 9 * k, 0, 84), 3.8, (h + 4, h + 5.4), "cyan", sides=14, glow=True) for k in range(5) for h in (6, 22, 38)],
        *desk(64), *rail(4, 60, 20, 1.6), *rail(84, 124, 20, 1.6),
    ]
    step = curve(6, [(0, 0), (.6, 60), (1, 60), (1.6, 120), (2, 120), (2.6, 180), (3, 180), (3.6, 240), (4, 240), (4.6, 300), (5, 300), (5.6, 360), (6, 360)])
    cans = [s for k in range(6) for s in (drum("y", (c[0] + 17 * math.cos(k * math.pi / 3), 0, c[2] + 17 * math.sin(k * math.pi / 3)), 4, (12, 22), "white", "copper", sides=14),)]
    table = group([drum("y", c, 22, (12, 13), "bright", sides=32), *cans], swing("y", c, step))
    drop = group([drum("y", (44, 0, 73), 2.4, (42, 47), "fire", "bright", sides=12, glow=True)], slide((0, -1, 0), curve(1, [(0, 0), (.1, 0), (.4, 22), (1, 22)])), swell((44, 44, 73), curve(1, [(0, 1), (.36, 1), (.4, 0), (.98, 0), (1, 1)])), when=RUN)
    screw = group([drum("y", (44, 0, 39), 3.4, (30, 50), "brass", sides=8), box(39, 44, 38, 49, 47, 40, "red")], spin("y", (44, 0, 39), .8), when=RUN)
    out = riding(drum("y", (76, 0, 56), 4, (14, 24), "white", "copper", sides=14), (76, 19, 56), (1, 0, 0), 42, 5, 4)
    return rig((8, 5, 6), group(still), table, drop, screw, out, lamp(44, 72, 56))


def coolant_pump():
    """Two pump sets on plinths under a header, valve wheels in front, an expansion tank behind. 6 x 4 x 5."""
    sets = [_pump(8, z, 60, "green") for z in (30, 52)]
    still = [
        *_floor(6, 5), *sets[0][0], *sets[1][0], *[drum("y", (58, 0, z), 4, (22, 40), "red", sides=14) for z in (30, 52)], drum("z", (58, 42, 0), 5, (20, 72), "red", sides=16), drum("x", (0, 42, 30), 4, (58, 96), "red", sides=14), drum("x", (0, 14, 30), 4, (62, 96), "copper", sides=14), drum("x", (0, 14, 52), 4, (62, 86), "copper", sides=14), drum("z", (84, 14, 0), 4, (30, 54), "copper", sides=14), *[drum("x", (0, h, 30), 6, (x, x + 2.4), "cast_rivet", sides=14) for h, x in ((42, 70), (42, 90), (14, 74), (14, 92))],
        *[drum("z", (x, h, 0), 5, (20, 21.4), "red", hollow=3.6, sides=16) for x, h in ((78, 42), (78, 14))], *[box(x - .7, h - 5, 20.3, x + .7, h + 5, 21, "red") for x, h in ((78, 42), (78, 14))], *[drum("z", (x, h, 0), 1, (20, 28), "steel", sides=8) for x, h in ((78, 42), (78, 14))],
        drum("x", (0, 40, 70), 8, (6, 50), "white", "bright", sides=22), *[box(x, 1.6, 66, x + 4, 33, 74, "gray") for x in (10, 42)], drum("x", (0, 40, 70), 8.8, (26, 29), "cast_rivet", sides=22), drum("z", (18, 41, 0), 3, (61, 62), "gauge", sides=14), *desk(48), *rail(4, 44, 16, 1.6),
    ]
    beat = [pulse([drum("x", (0, 42, 30), 4.6, (x, x + 3), "hot", sides=14, glow=True)], (x + 1.5, 42, 30), 1.5, .3 * k, .3) for k, x in enumerate((64, 82))]
    return rig((6, 4, 5), group(still), sets[0][1], sets[1][1], beat, lamp(28, 48, 70))


def drill_power():
    """Power house of a drill: a V engine with two stacks, its radiator, an oil tank and the hose rack. 6 x 5 x 5."""
    still = [
        *_floor(6, 5), box(20, 1.6, 30, 74, 8, 70, "cast"), box(24, 8, 36, 70, 26, 64, "graphite"), *[box(26 + 9 * k, 24, z, 33 + 9 * k, 34, z + 9, "cast_rivet") for k in range(5) for z in (36, 55)], *[drum("z", (29.5 + 9 * k, 29, 0), 1.6, (33, 36), "copper", sides=8) for k in range(5)], drum("x", (0, 33, 34), 2.4, (24, 70), "copper", sides=12), drum("x", (0, 33, 66), 2.4, (24, 70), "copper", sides=12),
        *[drum("y", (66, 0, z), 3.4, (33, 70), "bright", "soot", hollow=2.4, sides=14) for z in (34, 66)], *[drum("y", (66, 0, z), 5, (44, 60), "cast", sides=16) for z in (34, 66)],
        # radiator with its shroud, belt guard
        box(4, 4, 28, 10, 48, 72, "vent"), *[box(3, h, 27, 12, h + 3, 73, "lamp_amber") for h in (2, 47)], *[box(3, 4, z, 12, 48, z + 2, "lamp_amber") for z in (27, 71)], drum("x", (0, 26, 50), 19, (10, 14), "cast", hollow=17.4, sides=24),
        # hydraulic pump at the far end, tank, hoses toward the mast
        drum("x", (0, 17, 50), 8, (70, 82), "green", "cast", sides=18), box(80, 1.6, 62, 94, 44, 78, "lamp_amber"), box(82, 12, 61.3, 92, 36, 62.1, "vent"), *[drum("y", (86, 0, 30 + 7 * k), 2, (2, 30), "graphite", sides=10) for k in range(4)], *[drum("x", (0, 30, 30 + 7 * k), 2, (84, 96), "graphite", sides=10) for k in range(4)], box(82, 26, 27, 90, 28, 55, "cast_rivet"), *desk(48), *rail(4, 44, 18, 1.6), *rail(68, 92, 18, 1.6),
    ]
    fan = group([box(11.4, 26 - 2.4, 50, 12.6, 26 + 2.4, 67, "bright", turn=("x", 60 * k, (12, 26, 50))) for k in range(6)] + [drum("x", (0, 26, 50), 3, (11, 15), "brass", sides=12)], spin("x", (12, 26, 50), .5))
    shaft = group([drum("x", (0, 17, 50), 3, (14, 24), "bright", sides=6)], spin("x", (0, 17, 50), .5))
    rock = [group([box(27 + 9 * k, 34, 40, 32 + 9 * k, 36, 42, "brass"), box(27 + 9 * k, 34, 58, 32 + 9 * k, 36, 60, "brass")], slide((0, 1, 0), curve(.4, [(0, 0), (.2, 1.6), (.4, 0)], phase=.08 * k))) for k in range(5)]
    smoke = [p for z in (34, 66) for p in puffs((66, 71, z), 12, 4, 2.6, 2.2, "smoke")]
    return rig((6, 5, 5), group(still), fan, shaft, rock, smoke, lamp(87, 45, 70))


def drill_shaker():
    """Cuttings cross two shaking screens over a slurry tank; lumps roll off to a skip, slurry is stirred. 7 x 5 x 5."""
    still = [
        *_floor(7, 5), box(6, 1.6, 26, 76, 20, 72, "cast_rivet"), *[box(5, 18, z, 77, 21, z + 2, "lamp_amber") for z in (25, 71)], *[box(x, 18, 25, x + 2, 21, 73, "lamp_amber") for x in (5, 75)], box(8, 17, 28, 74, 18.4, 70, "water"),
        *[box(x, 20, z, x + 3, 44, z + 3, "gray") for x in (8, 60) for z in (28, 67)], *[drum("y", (x + 1.5, 0, z + 1.5), 2.6, (36, 42), "steel", sides=10) for x in (8, 60) for z in (28, 67)],
        # header box at the top end, chute and skip at the low end
        *[box(x, 1.6, z, x + 3, 48, z + 3, "gray") for x in (2, 17) for z in (22, 74)], *[box(2, 45, z, 20, 48, z + 3, "gray") for z in (22, 74)], *[box(x, 45, 22, x + 3, 48, 77, "gray") for x in (2, 17)], box(4, 48, 30, 18, 66, 68, "green"), drum("y", (11, 0, 49), 6, (66, 78), "green_rivet", sides=16), box(82, 1.6, 34, 108, 18, 64, "red"), *[box(81, 16, z, 109, 19, z + 2, "cast_rivet") for z in (33, 63)], box(84, 14, 36, 106, 17, 62, "stone"), *[box(88 + 6 * k, 17, 42 + 6 * (k % 2), 93 + 6 * k, 20, 48 + 6 * (k % 2), ("ore", "copper", "stone")[k]) for k in range(3)], *desk(48), *rail(4, 44, 18, 1.6), *rail(68, 108, 18, 1.6),
    ]
    shake = slide((1, .5, 0), curve(.24, [(0, -.8), (.12, .8), (.24, -.8)]))
    deck = group([box(10, 44, 31, 78, 46, 67, "vent", turn=("z", -10, (10, 45, 49))), *[box(10, 44, z, 78, 51, z + 2, "lamp_amber", turn=("z", -10, (10, 45, 49))) for z in (29, 67)], drum("z", (42, 50, 0), 4, (26, 72), "red", "cast", sides=14)], shake)
    lumps = [group([box(20, 47, 36 + 7 * (k % 4), 23.4, 50, 39.4 + 7 * (k % 4), ("ore", "stone", "copper")[k % 3])], slide((1, -.18, 0), curve(2.4, [(0, 0), (2.4, 60)], phase=.4 * k)), swell((21.7, 48, 37.7 + 7 * (k % 4)), curve(2.4, [(0, 0), (.2, 1), (2.2, 1), (2.4, 0)], phase=.4 * k)), when=RUN) for k in range(6)]
    rain = [pulse([box(x, 20, 40 + 4 * (k % 3), x + 1.6, 36, 42 + 4 * (k % 3), "water")], (x, 36, 42), .7, .13 * k, .4) for k, x in enumerate((20, 32, 44, 56, 66))]
    return rig((7, 5, 5), group(still), deck, lumps, rain, lamp(11, 78, 49))


RIGS = {f.__name__: f for f in (press_pump, seed_loader, ring_injector, fuel_canner, coolant_pump, drill_power, drill_shaker)}
BLOCKS = {name: name for name in RIGS}
