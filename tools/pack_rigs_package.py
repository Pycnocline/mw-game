"""Full-size machines of the packaging plant: stamping press, die bonder, wire bonder, moulding press,
trim and test handler, flip bonder, stack bonder. One block to the metre."""
import math

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, slide, sparks, spin, swell, swing
from pack_rigs_chip import RUN, cabinet, console


def rails(x0, x1, y, z):
    """The frame track every bonder shares: two rails with lead frames marching between them."""
    fixed = [box(x0, y - 1.5, z - 6, x1, y, z - 4.5, "bright"), box(x0, y - 1.5, z + 4.5, x1, y, z + 6, "bright"), box(x0, y - 3, z - 5, x1, y - 2, z + 5, "graphite")]
    pitch = 12
    n = int((x1 - x0) // pitch)
    strip = [box(x0 + pitch * k + 1, y - 1.4, z - 4.4, x0 + pitch * k + 10, y - .9, z + 4.4, "copper") for k in range(n - 1)]
    chips = [box(x0 + pitch * k + 3.5, y - .9, z - 2, x0 + pitch * k + 7.5, y - .3, z + 2, "graphite") for k in range(n - 1)]
    march = slide((1, 0, 0), curve(2, [(0, 0), (1.4, 0), (2, pitch)]))
    return [group(fixed), group(strip + chips, march)]


def reel(x, y, z, r=9, tex="copper"):
    """A turning reel of tape on a side arm."""
    return group([drum("z", (x, y, 0), r, (z, z + 1), "gray", sides=20), drum("z", (x, y, 0), r - 2, (z + 1, z + 6), tex, sides=16), drum("z", (x, y, 0), r, (z + 6, z + 7), "gray", sides=20),
                  box(x - .8, y - r + 1, z - .3, x + .8, y + r - 1, z, "graphite")], spin("z", (x, y, z), 8), when=RUN)


def frame_stamper():
    """Copper strip feeds off a coil into a four-post press that hits once a second. 6 x 5 x 4."""
    solids = [
        box(0, 0, 10, 96, 4, 60, "graphite"), box(34, 4, 14, 78, 20, 56, "green_rivet"), box(38, 20, 20, 74, 23, 50, "steel"),
        box(34, 62, 14, 78, 78, 56, "green_rivet"), box(38, 78, 22, 74, 80, 48, "graphite"), *console(80, 34, 22), box(79, 4, 22, 93, 46, 40, "white"),
        *[box(x - 3, 20, z - 3, x + 3, 62, z + 3, "bright") for x in (39, 73) for z in (18, 52)],
        box(12, 4, 24, 20, 30, 28, "steel"), box(12, 4, 44, 20, 30, 48, "steel"), box(28, 23.4, 29, 96, 24, 43, "copper"), box(78, 14, 28, 96, 23, 44, "gray"),
        box(35, 66, 13.6, 77, 68, 14.1, "lamp_amber", glow=True),
    ]
    coil = group([drum("x", (0, 30, 36), 1, (15, 17), "graphite"), drum("z", (16, 32, 0), 15, (29, 43), "copper", "coil", sides=24), drum("z", (16, 32, 0), 5, (26, 46), "graphite", sides=12)],
                 spin("z", (16, 32, 36), 9), when=RUN)
    hit = slide((0, 1, 0), curve(1, [(0, 0), (.35, 0), (.5, -14), (.58, -14), (.8, 0), (1, 0)]))
    ram = group([box(42, 46, 22, 70, 56, 50, "steel"), box(46, 40, 26, 66, 46, 46, "graphite"), drum("y", (56, 0, 36), 5, (56, 74), "bright", sides=16)], hit)
    wheel = group([drum("z", (56, 70, 0), 11, (7, 12), "cast", "steel", sides=24), box(54.6, 61, 6.6, 57.4, 79, 7, "bright")], spin("z", (56, 70, 9), 1), when=RUN)
    strip = group([box(78 + 6 * k, 24, 31, 82 + 6 * k, 24.4, 41, "bright") for k in range(2)], slide((1, 0, 0), curve(1, [(0, 0), (.6, 0), (1, 6)])))
    return rig((6, 5, 4), group(solids), coil, ram, wheel, strip, sparks((56, 25, 24), 1, .5, 9), lamp(74, 80, 40))


def bonder(head_tex, body, period, reach, reelwork):
    """The shell the bonders share: a waist-high bench, a hood behind, the frame track, a hopping head."""
    solids = [*cabinet(0, 0, 14, 64, 22, 46), box(0, 22, 36, 64, 46, 46, "white"), box(0, 44, 24, 64, 48, 46, "white"), box(1, 48, 25, 63, 49.5, 45, "graphite"),
              box(3, 43.4, 25, 61, 44, 27, "light", glow=True), box(0, 45, 23.6, 64, 46.2, 24.1, "cyan", glow=True), box(4, 37, 33, 60, 40, 36, "steel"), *console(49, 30, 34), *body]
    hop = slide((0, 1, 0), curve(period, [(0, 0), (.2 * period, -reach), (.3 * period, -reach), (.5 * period, 0), (.7 * period, 0), (.8 * period, -reach), (.9 * period, -reach), (period, 0)]))
    cross = slide((1, 0, 0), curve(period, [(0, 0), (.45 * period, 0), (.7 * period, -20), (.92 * period, -20), (period, 0)], ease=True))
    head = [group([box(31, 35, 26, 41, 42, 34, head_tex)], cross), group([box(34, 29, 27, 38, 37, 31, "gray"), drum("y", (36, 0, 29), .9, (26.2, 29), "bright", sides=8)], hop, cross)]
    return solids, [*rails(2, 62, 26, 26), *head, *reelwork, *lamp(60, 49.5, 40)]


def die_bonder():
    """Picks bare dies off a glowing wafer table and sets them on lead frames. 4 x 4 x 3."""
    c = (16, 0, 30)
    solids, moving = bonder("white", [drum("y", c, 12, (22, 23), "graphite", sides=24)], 1.6, 2, [group([box(50, 49.5, 34, 62, 60, 44, "white"), box(50.5, 60, 34.5, 61.5, 61, 43.5, "graphite")]), reel(56, 58, 26, 8)])
    table = group([drum("y", c, 11, (23, 23.8), "violet", "steel", sides=24)], spin("y", c, 12), when=RUN)
    return rig((4, 4, 3), group(solids), table, moving)


def wire_bonder():
    """A hair-fine gold arc for every leg of the chip: the head stitches four times a second. 4 x 4 x 3."""
    solids, moving = bonder("cyan", [box(6, 22, 31, 18, 34, 36, "gray"), box(7, 28, 30.7, 17, 33, 31.1, "screen", glow=True)], .5, 1.4, [group([box(3, 49.5, 36, 15, 60, 46, "white"), box(3.5, 60, 36.5, 14.5, 61, 45.5, "graphite")]), reel(12, 57, 28, 7, "brass")])
    spark = group([box(35.4, 25.4, 28.4, 36.6, 26.6, 29.6, "spark", glow=True)], swell((36, 26, 29), curve(.5, [(0, 0), (.1, 1), (.16, 0), (.5, 0)])), when=RUN)
    return rig((4, 4, 3), group(solids), moving, spark)


def mold_press():
    """Two heated platens close on a tray of chips and squeeze plastic round them. 5 x 5 x 4."""
    solids = [
        *cabinet(0, 0, 12, 80, 18, 60), *[drum("y", (x, 0, z), 3, (18, 66), "bright", sides=14) for x in (12, 52) for z in (20, 52)],
        box(6, 64, 14, 58, 74, 58, "white"), box(8, 74, 18, 56, 77, 54, "graphite"), box(16, 18, 20, 48, 26, 52, "steel_rivet"),
        box(6, 68, 13.6, 58, 69.4, 14.1, "lamp_amber", glow=True), drum("y", (32, 0, 36), 7, (52, 64), "steel", sides=16),
        box(62, 18, 16, 80, 50, 56, "white"), *console(65, 36, 16), drum("y", (71, 0, 40), 8, (50, 66), "gray", sides=16), drum("y", (71, 0, 40), 6, (66, 72), "graphite", sides=16),
    ]
    hot = group([box(15.6, 21, 19.6, 48.4, 22.4, 52.4, "hot", glow=True)], when=RUN)
    close = slide((0, 1, 0), curve(6, [(0, 0), (1.4, -14), (4, -14), (5.4, 0), (6, 0)], ease=True))
    platen = group([box(9, 44, 17, 55, 52, 55, "steel_rivet"), box(16, 40.5, 20, 48, 44, 52, "graphite")], close)
    glow = group([box(15.6, 42, 19.6, 48.4, 43, 52.4, "hot", glow=True)], close, when=RUN)
    tray = group([box(18, 26, 22, 46, 26.6, 50, "copper")] + [box(20 + 6.4 * i, 26.6, 24 + 6.4 * j, 24 + 6.4 * i, 28, 28 + 6.4 * j, "graphite") for i in range(4) for j in range(4)])
    return rig((5, 5, 4), group(solids), hot, platen, glow, tray, puffs((32, 30, 18), 14, 4, 5, 2, "puff", (0, -2)), lamp(76, 50, 50))


def trim_tester():
    """Chips ride a turret past sixteen glowing test sockets, then drop into bins. 6 x 4 x 4."""
    c = (32, 0, 36)
    solids = [*cabinet(0, 0, 10, 96, 20, 62), drum("y", c, 23, (20, 22), "graphite", sides=32), box(64, 20, 14, 96, 60, 60, "white"), *console(68, 38, 14), box(65, 60, 15, 95, 62, 59, "graphite"),
              box(64, 54, 13.6, 96, 55.4, 14.1, "cyan", glow=True), *[box(80, 20 + 6 * k, 13.4, 94, 24 + 6 * k, 14, "lamp_green" if k else "lamp_red") for k in range(3)],
              drum("y", c, 4, (22, 30), "steel", sides=16)]
    sockets = [group([box(32 + 19 * math.cos(a) - 1.6, 22, 36 + 19 * math.sin(a) - 1.6, 32 + 19 * math.cos(a) + 1.6, 23, 36 + 19 * math.sin(a) + 1.6, "lamp_green" if k % 5 else "cyan", glow=True)],
                     when=RUN) for k, a in enumerate(math.tau * k / 16 for k in range(16))]
    turret = [drum("y", c, 9, (30, 36), "white", "cyan", sides=20), drum("y", c, 20, (30, 31.6), "gray", hollow=15, sides=32)]
    for k in range(8):
        a = math.tau * k / 8
        x, z = 32 + 19 * math.cos(a), 36 + 19 * math.sin(a)
        turret += [drum("y", (x, 0, z), 1.6, (25, 34), "bright", sides=8), box(x - 1.4, 23.6, z - 1.4, x + 1.4, 25, z + 1.4, "graphite")]
        (x0, x1), (z0, z1) = (sorted((c + 8 * d, c + 16 * d)) for c, d in ((32, math.cos(a)), (36, math.sin(a))))
        turret.append(box(x0 - 1, 31.6, z0 - 1, x1 + 1, 33, z1 + 1, "steel") if k % 2 == 0 else
                      drum("y", (32 + 13 * math.cos(a), 0, 36 + 13 * math.sin(a)), 2, (30, 33), "steel", sides=10))
    return rig((6, 4, 4), group(solids), sockets, group(turret, spin("y", c, 8), when=RUN), lamp(90, 62, 50))


def flip_bonder():
    """Turns each die face down onto a field of solder balls under a heat lamp. 5 x 4 x 3."""
    solids = [*cabinet(0, 0, 14, 80, 22, 46), box(0, 22, 38, 80, 54, 46, "white"), box(0, 50, 22, 80, 56, 46, "white"), box(1, 56, 23, 79, 58, 45, "graphite"), box(0, 52, 21.6, 80, 53.4, 22.1, "violet", glow=True),
              *console(66, 32, 36), box(10, 22, 18, 30, 24, 36, "steel"), box(40, 22, 18, 62, 24, 36, "steel"), box(34, 24, 28, 37, 38, 34, "gray")]
    balls = group([box(43 + 2.6 * i, 24, 20.5 + 2.6 * j, 44.2 + 2.6 * i, 25, 21.7 + 2.6 * j, "bright") for i in range(7) for j in range(5)])
    arm = group([box(18, 36, 29, 36, 38, 33, "white"), box(16, 34.4, 27, 24, 36, 35, "graphite")], swing("z", (35.5, 37, 31), curve(4, [(0, 0), (.5, 0), (1.5, -180), (2, -180), (3, 0), (4, 0)], ease=True)))
    rest = group([box(33, 35, 27, 38, 39, 35, "graphite")])
    press = slide((0, 1, 0), curve(4, [(0, 0), (1.6, 0), (2.4, -14), (3.2, -14), (4, 0)], ease=True))
    head = group([drum("y", (51, 0, 27), 5, (40, 50), "white", sides=16), drum("y", (51, 0, 27), 6.4, (38.6, 40), "graphite", sides=16)], press)
    heat = group([drum("y", (51, 0, 27), 5.4, (38, 38.6), "hot", sides=16, glow=True)], press, when=RUN)
    return rig((5, 4, 3), group(solids), balls, arm, rest, head, heat, lamp(74, 58, 38))


def stack_bonder():
    """Memory dies pile up into a tower, layer on layer, inside a ring of light. 5 x 5 x 4."""
    c = (32, 0, 34)
    solids = [*cabinet(0, 0, 10, 80, 20, 60), box(0, 20, 52, 80, 76, 60, "white"), box(0, 70, 16, 80, 78, 60, "white"), box(1, 78, 17, 79, 80, 59, "graphite"), box(0, 73, 15.6, 80, 74.4, 16.1, "violet", glow=True),
              box(60, 20, 16, 80, 70, 52, "white"), *console(64, 40, 16), drum("y", c, 16, (20, 22), "steel", sides=28), box(4, 60, 46, 60, 64, 52, "steel")]
    ring = group([drum("y", c, 18, (24, 25.4), "cyan", hollow=16.4, sides=28, glow=True)], slide((0, 1, 0), curve(16, [(0, 0), (14, 24), (16, 0)])), when=RUN)
    layers = []
    for k in range(8):
        born = curve(16, [(0, 0), (1.5 * k + 1, 0), (1.5 * k + 1.3, 1), (14.6, 1), (15.2, 0), (16, 0)])
        y = 22 + 3 * k
        layers.append(group([box(23, y, 25, 41, y + 2.2, 43, "graphite"), box(23.6, y + 2.2, 25.6, 40.4, y + 3, 42.4, "copper")], swell((32, y, 34), born)))
    keys = [(0, 0)]
    for k in range(8):
        keys += [(1.5 * k + .6, 0), (1.5 * k + 1.1, 3 * k - 27), (1.5 * k + 1.5, 0)]
    head = group([box(25, 52, 27, 39, 58, 41, "white"), drum("y", c, 3, (58, 72), "bright", sides=14), box(26, 51.4, 28, 38, 52, 40, "cyan", glow=True)], slide((0, 1, 0), curve(16, keys + [(16, 0)])))
    return rig((5, 5, 4), group(solids), ring, layers, head, lamp(74, 80, 50))


RIGS = {"frame_stamper": frame_stamper, "die_bonder": die_bonder, "wire_bonder": wire_bonder, "mold_press": mold_press,
        "trim_tester": trim_tester, "flip_bonder": flip_bonder, "stack_bonder": stack_bonder}
BLOCKS = {
    "frame_stamper_t5": "frame_stamper", "die_bonder_t5": "die_bonder", "wire_bonder_t5": "wire_bonder", "mold_press_t5": "mold_press",
    "trim_tester_t5": "trim_tester", "flip_bonder_t6": "flip_bonder", "stack_bonder_t7": "stack_bonder",
}
CELLS = "shape"
