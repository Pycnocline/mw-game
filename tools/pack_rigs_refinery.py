"""Full-size machines of the refinery, one block to the metre: the two distillation columns,
the cracker, the reformer, the polymer reactor and the flare. Anything that moves is posed from game time."""
import math

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, spin, swell
from pack_rigs_chip import RUN, cabinet, console


def column(cx, cz, r, y0, y1, tex="bright", sides=24):
    """A vessel standing upright: shell, a flange every two blocks and a domed head."""
    at = (cx, 0, cz)
    out = [drum("y", at, r, (y0, y1), tex, "steel", sides=sides)]
    out += [drum("y", at, r + 1.4, (y, y + 2), "steel_rivet", hollow=r - .4, sides=sides) for y in range(int(y0) + 14, int(y1) - 4, 32)]
    out += [drum("y", at, r * .8, (y1, y1 + 4), tex, "steel", sides=sides), drum("y", at, r * .5, (y1 + 4, y1 + 7), "steel", sides=sides)]
    return out


def deck(cx, cz, r, y):
    """A round gallery with its rail."""
    at = (cx, 0, cz)
    out = [drum("y", at, r + 11, (y, y + 2), "gray", hollow=r, sides=24),
           drum("y", at, r + 11, (y + 15, y + 16.4), "lamp_amber", hollow=r + 9.6, sides=24)]
    for n in range(8):
        a = math.tau * (n + .5) / 8
        x, z = cx + math.cos(a) * (r + 10), cz + math.sin(a) * (r + 10)
        out.append(box(x - .6, y + 2, z - .6, x + .6, y + 15, z + .6, "gray"))
    return out


def ladder(x, z, y0, y1):
    return [box(x, y0, z, x + 1.4, y1, z + 1.4, "steel"), box(x + 12, y0, z, x + 13.4, y1, z + 1.4, "steel"),
            *[box(x + 1.4, y, z, x + 12, y + 1.2, z + 1.4, "bright") for y in range(int(y0) + 6, int(y1), 8)]]


def base(w, d):
    return [box(0, 0, 0, w * 16, 4, d * 16, "graphite"), box(2, 4, 2, w * 16 - 2, 4.6, d * 16 - 2, "gray")]


def atmos_tower():
    """A tall column with side draws at three heights and a fired heater at its foot. 6 x 16 x 6."""
    solids = [*base(6, 6), drum("y", (56, 0, 56), 26, (4.6, 24), "gray", hollow=22, sides=24), *column(56, 56, 24, 24, 232),
              *deck(56, 56, 24, 88), *deck(56, 56, 24, 160), *deck(56, 56, 24, 214), *ladder(50, 28, 4.6, 214),
              # overhead vapour line down the back
              drum("y", (56, 0, 56), 5, (239, 252), "steel", sides=12), box(52, 248, 56, 90, 256, 64, "steel"), box(84, 4.6, 58, 92, 256, 66, "copper")]
    for y, t in ((70, "copper"), (130, "lamp_amber"), (190, "steel")):
        solids += [drum("x", (0, y, 56), 4, (78, 96), t, sides=10), box(92, 4.6, 52, 96, y + 3, 60, t)]
    solids += [*cabinet(4, 4.6, 70, 34, 46, 94, "white"), box(8, 14, 69, 30, 30, 70.4, "graphite"), drum("y", (19, 0, 82), 6, (46, 120), "gray", "graphite", sides=12),
               *console(70, 30, 4), box(70, 4.6, 4, 82, 26, 10, "gray")]
    fire = group([box(10, 16, 68.6, 28, 28, 69.4, "hot", glow=True)], when=RUN)
    steam = puffs((19, 124, 82), 40, 3, 3, 5, "puff", (8, 4))
    return rig((6, 16, 6), group(solids), fire, steam, lamp(78, 26, 7))


def vacuum_tower():
    """A fat-bellied column under vacuum with its ejectors up beside the head. 5 x 13 x 5."""
    solids = [*base(5, 5), drum("y", (40, 0, 40), 20, (4.6, 22), "gray", hollow=17, sides=20), *column(40, 40, 18, 22, 56),
              *column(40, 40, 30, 58, 130, "steel"), *column(40, 40, 20, 134, 186),
              *deck(40, 40, 24, 56), *deck(40, 40, 20, 134), *ladder(34, 6, 4.6, 140),
              box(36, 190, 36, 72, 196, 44, "steel"), box(66, 4.6, 36, 74, 208, 44, "copper"),
              drum("z", (70, 196, 0), 7, (20, 70), "bright", sides=14), drum("z", (70, 178, 0), 6, (26, 66), "steel", sides=14),
              *cabinet(52, 4.6, 58, 76, 36, 78, "white"), *console(4, 28, 4), box(4, 4.6, 4, 16, 24, 10, "gray")]
    pump = group([drum("x", (0, 24, 20), 8, (58, 74), "green_rivet", "steel", sides=14)])
    wheel = group([drum("x", (0, 24, 20), 10, (74, 77), "steel", hollow=7, sides=16), box(74, 14, 18.6, 77, 34, 21.4, "steel")], spin("x", (75, 24, 20), 1.2), when=RUN)
    return rig((5, 13, 5), group(solids), pump, wheel, puffs((70, 208, 40), 0.1, 2, 2, 4, "puff", (6, 0)), lamp(12, 24, 7))


def cracker():
    """A reactor and a regenerator side by side, hot catalyst running between them. 8 x 14 x 8."""
    solids = [*base(8, 8)]
    for x, z, r, y0, y1 in ((38, 64, 26, 70, 196), (90, 68, 24, 34, 140)):
        solids += column(x, z, r, y0, y1, "bright" if x < 64 else "steel_rivet")
        solids += [box(x + s * (r - 8) - 3, 4.6, z + t * (r - 8) - 3, x + s * (r - 8) + 3, y0, z + t * (r - 8) + 3, "gray") for s in (-1, 1) for t in (-1, 1)]
        solids += deck(x, z, r, y1 - 20)
    solids += [  # riser, standpipe and flue
        drum("y", (38, 0, 64), 7, (4.6, 70), "copper", sides=12), box(34, 82, 60, 96, 90, 68, "copper"), box(38, 128, 62, 96, 136, 70, "graphite"),
        drum("y", (90, 0, 68), 9, (147, 224), "gray", "graphite", sides=16), box(32, 203, 60, 40, 216, 68, "steel"), box(32, 208, 60, 110, 216, 68, "steel"),
        box(104, 4.6, 64, 112, 216, 72, "steel"), *ladder(32, 30, 4.6, 176), *cabinet(4, 4.6, 4, 60, 30, 22), *console(20, 22, 4),
        *cabinet(78, 4.6, 104, 122, 40, 124),
    ]
    core = group([drum("y", (90, 0, 68), 24.6, (56, 66), "hot", hollow=23, sides=24, glow=True),
                  drum("y", (38, 0, 64), 8, (24, 40), "hot", hollow=6, sides=12, glow=True)], when=RUN)
    smoke = puffs((90, 216, 68), 8, 4, 4, 8, "puff", (10, 4))
    return rig((8, 14, 8), group(solids), core, smoke, lamp(54, 30, 13))


def reformer():
    """A long fired furnace with three reactors in front of it and a stack at the end. 10 x 8 x 6."""
    solids = [*base(10, 6), box(8, 4.6, 52, 126, 74, 90, "white"), box(6, 74, 50, 128, 80, 92, "graphite"),
              *[box(x, 4.6, 51, x + 3, 74, 52, "gray") for x in range(8, 124, 23)],
              drum("y", (140, 0, 72), 12, (4.6, 116), "gray", "graphite", sides=16), drum("y", (140, 0, 72), 14, (116, 128), "graphite", hollow=9, sides=16),
              box(124, 60, 66, 130, 72, 78, "steel"), box(8, 92, 28, 130, 97, 33, "copper"), *cabinet(132, 4.6, 6, 156, 40, 30), *console(138, 28, 6)]
    for x in (26, 66, 106):
        solids += column(x, 28, 16, 20, 84)
        solids += [box(x - 3, 90, 25, x + 3, 96, 33, "copper"), box(x - 12, 4.6, 24, x - 8, 22, 32, "gray"), box(x + 8, 4.6, 24, x + 12, 22, 32, "gray")]
    fire = group([box(x, 52, 50.6, x + 10, 64, 51.4, "hot", glow=True) for x in range(14, 120, 23)], when=RUN)
    return rig((10, 8, 6), group(solids), fire, puffs((140, 118, 72), 1, 3, 3, 9, "puff", (6, 6)), lamp(150, 40, 20))


def polymerizer():
    """A jacketed reactor on legs, stirred from the top, pellets running out underneath. 7 x 11 x 7."""
    solids = [*base(7, 7), *column(52, 60, 30, 48, 138), drum("y", (52, 0, 60), 32, (60, 112), "green_rivet", hollow=29, sides=24),
              *[box(x, 4.6, z, x + 7, 66, z + 7, "gray") for x in (18, 79) for z in (26, 87)], drum("y", (52, 0, 60), 12, (24, 48), "steel", sides=14),
              *deck(52, 60, 30, 112), *ladder(46, 12, 4.6, 112),
              # pellet silo and the bagging end
              drum("y", (94, 0, 88), 16, (40, 120), "bright", "steel", sides=18), drum("y", (94, 0, 88), 8, (20, 40), "steel", sides=14),
              box(90, 4.6, 72, 98, 20, 76, "gray"), box(52, 24, 56, 98, 30, 62, "steel"), box(91, 120, 58, 97, 126, 90, "copper"), box(52, 145, 57, 97, 151, 63, "copper"),
              box(91, 120, 58, 97, 151, 64, "copper"), *cabinet(4, 4.6, 92, 40, 34, 108), *console(70, 26, 4), box(68, 4.6, 4, 84, 22, 10, "gray")]
    stir = group([drum("y", (52, 0, 60), 4, (145, 170), "steel", sides=12), box(34, 162, 57, 70, 166, 63, "lamp_amber")], spin("y", (52, 0, 60), 2.5), when=RUN)
    motor = group([drum("y", (52, 0, 60), 9, (170, 176), "graphite", "cyan", sides=14)])
    pellets = group([box(64 + 6 * k, 30, 57, 67 + 6 * k, 33, 61, "white") for k in range(5)],
                    swell((82, 31, 59), curve(1.2, [(0, 1), (.6, .5), (1.2, 1)])), when=RUN)
    return rig((7, 11, 7), group(solids), stir, motor, pellets, lamp(76, 22, 7))


def flare():
    """A slim stack in a guyed mast with the flame on top. 3 x 17 x 3."""
    solids = [*base(3, 3), drum("y", (24, 0, 24), 6, (4.6, 262), "steel", sides=12), drum("y", (24, 0, 24), 8, (262, 272), "graphite", hollow=5, sides=12),
              *[box(x, 4.6, z, x + 3, 240, z + 3, "lamp_amber" if x == z else "gray") for x in (6, 39) for z in (6, 39)],
              *[s for y in range(40, 241, 40) for s in (box(6, y, 6, 42, y + 2, 9, "gray"), box(6, y, 39, 42, y + 2, 42, "gray"),
                                                        box(6, y, 6, 9, y + 2, 42, "gray"), box(39, y, 6, 42, y + 2, 42, "gray"))],
              *cabinet(28, 4.6, 5, 46, 30, 14), *console(31, 22, 5)]
    flames = []
    for k, (r, h, period) in enumerate(((7, 16, .5), (5, 22, .7), (3, 27, .4))):
        cube = box(24 - r, 272, 24 - r, 24 + r, 272 + h - 11, 24 + r, "hot", glow=True, turn=("y", 30 * k, (24, 272, 24)))
        flames.append(group([cube], swell((24, 272, 24), curve(period, [(0, .7), (period / 2, 1), (period, .7)])), when=RUN))
    return rig((3, 17, 3), group(solids), flames, lamp(42, 30, 8))


RIGS = {"refinery_atmos": atmos_tower, "refinery_vacuum": vacuum_tower, "refinery_cracker": cracker,
        "refinery_reformer": reformer, "refinery_polymerizer": polymerizer, "refinery_flare": flare}
BLOCKS = {
    "refinery_atmos_tower_t4": "refinery_atmos", "refinery_vacuum_tower_t4": "refinery_vacuum", "refinery_cracker_t4": "refinery_cracker",
    "refinery_reformer_t4": "refinery_reformer", "refinery_polymerizer_t4": "refinery_polymerizer", "refinery_flare_t4": "refinery_flare",
}
CELLS = "shape"
