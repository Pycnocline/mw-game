"""Full-size machines of the refinery, one block to the metre: the two distillation columns,
the cracker, the reformer, the polymer reactor and the flare. Anything that moves is posed from game time."""
from pack_rig_kit import box, curve, drum, group, ladder, lamp, puffs, rig, ring_rail, spin, swell
from pack_rigs_chip import RUN


def column(cx, cz, r, y0, y1, tex="bright", sides=24):
    """A vessel standing upright: shell, a flange every two blocks and a domed head."""
    at = (cx, 0, cz)
    out = [drum("y", at, r, (y0, y1), tex, "steel", sides=sides)]
    out += [drum("y", at, r + 1.4, (y, y + 2), "steel_rivet", hollow=r - .4, sides=sides) for y in range(int(y0) + 14, int(y1) - 4, 32)]
    out += [drum("y", at, r * .8, (y1, y1 + 4), tex, "steel", sides=sides), drum("y", at, r * .5, (y1 + 4, y1 + 7), "steel", sides=sides)]
    return out


WIDE = 18  # how far a gallery stands out from the shell


def deck(cx, cz, r, y, gates=(270,)):
    """A round gallery wide enough to walk, its rail open at the `gates`."""
    return [drum("y", (cx, 0, cz), r + WIDE, (y, y + 2), "gray", hollow=r, sides=24),
            *ring_rail(cx, cz, r + WIDE - 1.2, y + 2, gates=gates)]


def arm(cx, cz, deg, near, far, y0, y1, half, tex):
    """A beam or pipe pointing out from an axis at `deg` (0 east, 90 south), between two distances from it."""
    return box(cx + near, y0, cz - half, cx + far, y1, cz + half, tex, turn=("y", -deg, (cx, 0, cz)))


def way_up(cx, cz, out, y0, y1):
    """A ladder from the ground to the front of a deck `out` wide whose plate lies at `y1`. Its gate is at 270."""
    z = cz - out
    return [*ladder(cx - 6.7, z - 4, y0, y1 + 2), box(cx - 9, y1, z - 2.6, cx + 9, y1 + 2, z + 2, "gray")]


def way_on(cx, cz, out, y0, y1, side):
    """A ladder from one deck to the next, front left (`side` -1) or front right (1), from a porch that stands
    clear of the deck above. Gates: `270 + 30 * side` below, `270 + 45 * side` above."""
    x, z, edge = cx + side * .7 * out, cz - out, cz - .714 * out
    a, b = sorted((x + side * 9, x - side * 21))
    rails = [box(a, y0 + 2 + h, z - 12, b, y0 + 3.4 + h, z - 10.6, "lamp_amber") for h in (7.5, 15)]
    rails += [box(x + side * 9 - .7, y0 + 2 + h, z - 12, x + side * 9 + .7, y0 + 3.4 + h, edge, "lamp_amber") for h in (7.5, 15)]
    posts = [box(px - .7, y0 + 2, z - 12, px + .7, y0 + 17, z - 10.6, "gray") for px in (a + .7, b - .7)]
    return [box(a, y0, z - 12, b, y0 + 2, edge + 2, "gray"), *rails, *posts, *ladder(x - 6.7, z + 2, y0 + 2, y1 + 2),
            box(x - 9, y1, z + 3.4, x + 9, y1 + 2, edge + 2, "gray")]


def base(w, d):
    return [box(0, 0, 0, w * 16, 4, d * 16, "graphite"), box(2, 4, 2, w * 16 - 2, 4.6, d * 16 - 2, "gray")]


def atmos_tower():
    """A tall column with side draws at three heights, a deck at each and ladders all the way up. 6 x 16 x 6."""
    x, z, out = 54, 54, 24 + WIDE
    solids = [*base(6, 6), drum("y", (x, 0, z), 26, (4.6, 24), "gray", hollow=22, sides=24), *column(x, z, 24, 24, 232),
              *deck(x, z, 24, 88, (270, 240)), *deck(x, z, 24, 160, (225, 300)), *deck(x, z, 24, 214, (315,)),
              *way_up(x, z, out, 4.6, 88), *way_on(x, z, out, 88, 160, -1), *way_on(x, z, out, 160, 214, 1),
              # overhead vapour line down the back corner, clear of the decks
              drum("y", (x, 0, z), 5, (239, 252), "steel", sides=12), arm(x, z, 45, 0, 56, 248, 256, 4, "steel"), arm(x, z, 45, 48, 56, 4.6, 256, 4, "copper")]
    for y, t in ((70, "copper"), (130, "lamp_amber"), (203, "steel")):
        solids.append(arm(x, z, 135, 22, 50, y - 4, y + 4, 4, t))
    solids.append(arm(x, z, 135, 48, 56, 4.6, 207, 4, "steel"))
    return rig((6, 16, 6), group(solids), lamp(78, 26, 7))


def vacuum_tower():
    """A fat-bellied column under vacuum with its ejectors up beside the head and a deck on its shoulder. 5 x 13 x 5."""
    x, z = 40, 42
    solids = [*base(5, 5), drum("y", (x, 0, z), 20, (4.6, 22), "gray", hollow=17, sides=20), *column(x, z, 18, 22, 56),
              *column(x, z, 30, 58, 130, "steel"), *column(x, z, 20, 134, 186),
              *deck(x, z, 20, 137), *way_up(x, z, 20 + WIDE, 4.6, 137),
              arm(x, z, 45, 0, 50, 190, 196, 4, "steel"), arm(x, z, 45, 42, 50, 4.6, 208, 4, "copper"),
              drum("z", (70, 196, 0), 7, (20, 70), "bright", sides=14), drum("z", (70, 178, 0), 6, (26, 66), "steel", sides=14)]
    return rig((5, 13, 5), group(solids), puffs((72, 208, 74), 0.1, 2, 2, 4, "puff", (6, 0)), lamp(12, 24, 7))


def cracker():
    """A reactor and a regenerator side by side, hot catalyst running between them; a deck round the reactor. 8 x 14 x 8."""
    x, z, far = 45, 64, 98
    solids = [*base(8, 8)]
    for at, deep, r, y0, y1 in ((x, z, 26, 70, 196), (far, 68, 24, 34, 140)):
        solids += column(at, deep, r, y0, y1, "bright" if at < 64 else "steel_rivet")
        solids += [box(at + s * (r - 8) - 3, 4.6, deep + t * (r - 8) - 3, at + s * (r - 8) + 3, y0, deep + t * (r - 8) + 3, "gray") for s in (-1, 1) for t in (-1, 1)]
    solids += [*deck(x, z, 26, 172), *way_up(x, z, 26 + WIDE, 4.6, 172),  # riser, standpipe and flue
        drum("y", (x, 0, z), 7, (4.6, 70), "copper", sides=12), box(x - 4, 82, 60, 104, 90, 68, "copper"), box(x, 128, 62, 104, 136, 70, "graphite"),
        drum("y", (far, 0, 68), 9, (147, 224), "gray", "graphite", sides=16), box(x - 6, 203, 60, x + 2, 217, 68, "steel"), box(x - 6, 209, 60, 126, 217, 68, "steel"),
        box(120, 4.6, 64, 126, 217, 72, "steel"),
    ]
    core = group([drum("y", (far, 0, 68), 24.6, (56, 66), "hot", hollow=23, sides=24, glow=True),
                  drum("y", (x, 0, z), 8, (24, 40), "hot", hollow=6, sides=12, glow=True)], when=RUN)
    smoke = puffs((far, 216, 68), 8, 4, 4, 8, "puff", (10, 4))
    return rig((8, 14, 8), group(solids), core, smoke, lamp(54, 30, 13))


def reformer():
    """A long fired furnace with three reactors in front of it and a stack at the end. 10 x 8 x 6."""
    solids = [*base(10, 6), box(8, 4.6, 52, 126, 74, 90, "white"), box(6, 74, 50, 128, 80, 92, "graphite"),
              *[box(x, 4.6, 51, x + 3, 74, 52, "gray") for x in range(8, 124, 23)],
              drum("y", (140, 0, 72), 12, (4.6, 116), "gray", "graphite", sides=16), drum("y", (140, 0, 72), 14, (116, 128), "graphite", hollow=9, sides=16),
              box(124, 60, 66, 130, 72, 78, "steel"), box(8, 92, 28, 130, 97, 33, "copper")]
    for x in (26, 66, 106):
        solids += column(x, 28, 16, 20, 84)
        solids += [box(x - 3, 90, 25, x + 3, 96, 33, "copper"), box(x - 12, 4.6, 24, x - 8, 22, 32, "gray"), box(x + 8, 4.6, 24, x + 12, 22, 32, "gray")]
    fire = group([box(x, 52, 50.6, x + 10, 64, 51.4, "hot", glow=True) for x in range(14, 120, 23)], when=RUN)
    return rig((10, 8, 6), group(solids), fire, puffs((140, 118, 72), 1, 3, 3, 9, "puff", (6, 6)), lamp(150, 40, 20))


def polymerizer():
    """A jacketed reactor on legs, stirred from the top, pellets running out underneath. 7 x 11 x 7."""
    solids = [*base(7, 7), *column(52, 60, 30, 48, 138), drum("y", (52, 0, 60), 32, (60, 112), "green_rivet", hollow=29, sides=24),
              *[box(x, 4.6, z, x + 7, 66, z + 7, "gray") for x in (18, 79) for z in (26, 87)], drum("y", (52, 0, 60), 12, (24, 48), "steel", sides=14),
              *deck(52, 60, 30, 112), *way_up(52, 60, 30 + WIDE, 4.6, 112),
              # pellet silo and the bagging end, all of it lower than the gallery
              drum("y", (94, 0, 88), 16, (40, 100), "bright", "steel", sides=18), drum("y", (94, 0, 88), 8, (20, 40), "steel", sides=14),
              box(90, 4.6, 72, 98, 20, 76, "gray"), box(52, 24, 56, 98, 30, 62, "steel"), box(102, 102, 57, 108, 108, 92, "copper"), box(52, 145, 57, 108, 151, 63, "copper"),
              box(102, 102, 57, 108, 151, 63, "copper"), box(96, 98, 84, 108, 108, 92, "copper")]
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
                                                        box(6, y, 6, 9, y + 2, 42, "gray"), box(39, y, 6, 42, y + 2, 42, "gray"))]]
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
