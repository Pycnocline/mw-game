"""Work stations of the packaging plant: stamping press, die bonder, wire bonder, moulding press,
trim and test handler, flip bonder, stack bonder. One block to the metre.
Switchgear and operator desks are the shared cabinets, not part of these."""
import math

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, slide, sparks, spin, swell, swing
from pack_rigs_chip import RUN, cabinet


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
    """Copper strip feeds off a coil into a four-post press that hits once a second. 5 x 5 x 4."""
    solids = [
        box(0, 0, 10, 80, 4, 64, "graphite"), box(34, 4, 14, 78, 20, 56, "green_rivet"), box(38, 20, 20, 74, 23, 50, "steel"),
        box(34, 62, 14, 78, 78, 56, "green_rivet"), box(38, 78, 22, 74, 80, 48, "graphite"),
        *[box(x - 3, 20, z - 3, x + 3, 62, z + 3, "bright") for x in (39, 73) for z in (18, 52)],
        box(12, 4, 24, 20, 30, 28, "steel"), box(12, 4, 44, 20, 30, 48, "steel"), box(28, 23.4, 29, 80, 24, 43, "copper"), box(44, 66, 13.4, 66, 76, 14.2, "white"), box(36, 6, 56, 76, 40, 64, "gray"),
        box(35, 66, 13.6, 77, 68, 14.1, "lamp_amber", glow=True),
    ]
    coil = group([drum("x", (0, 30, 36), 1, (15, 17), "graphite"), drum("z", (16, 32, 0), 15, (29, 43), "copper", "coil", sides=24), drum("z", (16, 32, 0), 5, (26, 46), "graphite", sides=12)],
                 spin("z", (16, 32, 36), 9), when=RUN)
    hit = slide((0, 1, 0), curve(1, [(0, 0), (.35, 0), (.5, -14), (.58, -14), (.8, 0), (1, 0)]))
    ram = group([box(42, 46, 22, 70, 56, 50, "steel"), box(46, 40, 26, 66, 46, 46, "graphite"), drum("y", (56, 0, 36), 5, (56, 74), "bright", sides=16)], hit)
    wheel = group([drum("z", (56, 70, 0), 11, (7, 12), "cast", "steel", sides=24), box(54.6, 61, 6.6, 57.4, 79, 7, "bright")], spin("z", (56, 70, 9), 1), when=RUN)
    return rig((5, 5, 4), group(solids), coil, ram, wheel, sparks((56, 25, 24), 1, .5, 9), lamp(74, 80, 40))


def bonder(head_tex, body, period, reach, reelwork):
    """The shell the bonders share: a waist-high bench, a hood behind, the frame track, a hopping head."""
    solids = [*cabinet(0, 0, 12, 48, 22, 48), box(0, 22, 38, 48, 46, 48, "white"), box(0, 44, 24, 48, 48, 48, "white"), box(1, 48, 25, 47, 49.5, 47, "graphite"),
              box(2, 43.4, 25, 46, 44, 27, "light", glow=True), box(0, 45, 23.6, 48, 46.2, 24.1, "cyan", glow=True), box(0, 37, 35, 48, 40, 38, "steel"), *body]
    hop = slide((0, 1, 0), curve(period, [(0, 0), (.2 * period, -reach), (.3 * period, -reach), (.5 * period, 0), (.7 * period, 0), (.8 * period, -reach), (.9 * period, -reach), (period, 0)]))
    cross = slide((1, 0, 0), curve(period, [(0, 0), (.45 * period, 0), (.7 * period, -16), (.92 * period, -16), (period, 0)], ease=True))
    head = [group([box(23, 35, 26, 33, 42, 35, head_tex)], cross), group([box(26, 29, 27, 30, 37, 31, "gray"), drum("y", (28, 0, 29), .9, (26.2, 29), "bright", sides=8)], hop, cross)]
    return solids, [*rails(0, 48, 26, 26), *head, *reelwork, *lamp(44, 49.5, 42)]


def die_bonder():
    """Picks bare dies off a glowing wafer table and sets them on lead frames. 3 x 4 x 3."""
    c = (12, 0, 30)
    solids, moving = bonder("white", [drum("y", c, 11, (22, 23), "graphite", sides=24)], 1.6, 2, [group([box(18, 49.5, 36, 30, 60, 46, "white"), box(18.5, 60, 36.5, 29.5, 61, 45.5, "graphite")]), reel(24, 55, 27, 8)])
    table = group([drum("y", c, 10, (23, 23.8), "violet", "steel", sides=24)], spin("y", c, 12), when=RUN)
    return rig((3, 4, 3), group(solids), table, moving)


def wire_bonder():
    """A hair-fine gold arc for every leg of the chip: the head stitches four times a second. 3 x 4 x 3."""
    solids, moving = bonder("cyan", [box(3, 22, 32, 13, 34, 38, "gray"), box(4, 28, 31.7, 12, 33, 32.1, "screen", glow=True)], .5, 1.4, [group([box(6, 49.5, 36, 18, 60, 46, "white"), box(6.5, 60, 36.5, 17.5, 61, 45.5, "graphite")]), reel(14, 56, 28, 7, "brass")])
    spark = group([box(27.4, 25.4, 28.4, 28.6, 26.6, 29.6, "spark", glow=True)], swell((28, 26, 29), curve(.5, [(0, 0), (.1, 1), (.16, 0), (.5, 0)])), when=RUN)
    return rig((3, 4, 3), group(solids), moving, spark)


def mold_press():
    """Two heated platens close on a tray of chips and squeeze plastic round them. 4 x 5 x 4."""
    solids = [
        *cabinet(0, 0, 10, 64, 18, 64), *[drum("y", (x, 0, z), 3, (18, 66), "bright", sides=14) for x in (12, 52) for z in (20, 52)],
        box(6, 64, 14, 58, 74, 58, "white"), box(8, 74, 18, 56, 77, 54, "graphite"), box(16, 18, 20, 48, 26, 52, "steel_rivet"),
        box(6, 68, 13.6, 58, 69.4, 14.1, "lamp_amber", glow=True), drum("y", (32, 0, 36), 7, (52, 64), "steel", sides=16),
        box(22, 26, 58, 42, 64, 64, "gray"), box(24, 66, 13, 40, 72, 14.2, "screen", glow=True), *[drum("y", (x, 0, 60), 1.4, (18, 66), "copper", sides=8) for x in (17, 47)],
    ]
    hot = group([box(15.6, 21, 19.6, 48.4, 22.4, 52.4, "hot", glow=True)], when=RUN)
    close = slide((0, 1, 0), curve(6, [(0, 0), (1.4, -14), (4, -14), (5.4, 0), (6, 0)], ease=True))
    platen = group([box(9, 44, 17, 55, 52, 55, "steel_rivet"), box(16, 40.5, 20, 48, 44, 52, "graphite")], close)
    glow = group([box(15.6, 42, 19.6, 48.4, 43, 52.4, "hot", glow=True)], close, when=RUN)
    tray = group([box(18, 26, 22, 46, 26.6, 50, "copper")] + [box(20 + 6.4 * i, 26.6, 24 + 6.4 * j, 24 + 6.4 * i, 28, 28 + 6.4 * j, "graphite") for i in range(4) for j in range(4)])
    return rig((4, 5, 4), group(solids), hot, platen, glow, tray, puffs((32, 30, 18), 14, 4, 5, 2, "puff", (0, -2)), lamp(54, 74, 50))


def trim_tester():
    """Chips ride a turret past sixteen glowing test sockets, then drop into bins. 4 x 4 x 4."""
    c = (32, 0, 36)
    solids = [*cabinet(0, 0, 10, 64, 20, 64), drum("y", c, 23, (20, 22), "graphite", sides=32), box(0, 20, 59, 64, 58, 64, "white"), box(0, 56, 40, 64, 61, 64, "white"), box(1, 61, 41, 63, 62.4, 63, "graphite"),
              box(0, 57.6, 39.6, 64, 59, 40.1, "cyan", glow=True), box(6, 55, 44, 58, 56, 48, "light", glow=True), box(20, 40, 58.4, 44, 52, 59.2, "screen", glow=True),
              *[box(6 + 18 * k, 6, 5, 20 + 18 * k, 15, 10.4, "lamp_green" if k else "red") for k in range(3)], drum("y", c, 4, (22, 30), "steel", sides=16)]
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
    return rig((4, 4, 4), group(solids), sockets, group(turret, spin("y", c, 8), when=RUN), lamp(58, 58, 46))


def flip_bonder():
    """Turns each die face down onto a field of solder balls under a heat lamp. 4 x 4 x 3."""
    solids = [*cabinet(0, 0, 12, 64, 22, 48), box(0, 22, 38, 64, 54, 48, "white"), box(0, 50, 22, 64, 56, 48, "white"), box(1, 56, 23, 63, 58, 47, "graphite"), box(0, 52, 21.6, 64, 53.4, 22.1, "violet", glow=True),
              box(6, 38, 37.4, 18, 48, 38.2, "screen", glow=True), box(10, 22, 18, 30, 24, 36, "steel"), box(40, 22, 18, 62, 24, 36, "steel"), box(34, 24, 28, 37, 38, 34, "gray")]
    balls = group([box(43 + 2.6 * i, 24, 20.5 + 2.6 * j, 44.2 + 2.6 * i, 25, 21.7 + 2.6 * j, "bright") for i in range(7) for j in range(5)])
    arm = group([box(18, 36, 29, 36, 38, 33, "white"), box(16, 34.4, 27, 24, 36, 35, "graphite")], swing("z", (35.5, 37, 31), curve(4, [(0, 0), (.5, 0), (1.5, -180), (2, -180), (3, 0), (4, 0)], ease=True)))
    rest = group([box(33, 35, 27, 38, 39, 35, "graphite")])
    press = slide((0, 1, 0), curve(4, [(0, 0), (1.6, 0), (2.4, -14), (3.2, -14), (4, 0)], ease=True))
    head = group([drum("y", (51, 0, 27), 5, (40, 50), "white", sides=16), drum("y", (51, 0, 27), 6.4, (38.6, 40), "graphite", sides=16)], press)
    heat = group([drum("y", (51, 0, 27), 5.4, (38, 38.6), "hot", sides=16, glow=True)], press, when=RUN)
    return rig((4, 4, 3), group(solids), balls, arm, rest, head, heat, lamp(58, 58, 40))


def stack_bonder():
    """Memory dies pile up into a tower, layer on layer, inside a ring of light. 4 x 5 x 4."""
    c = (32, 0, 34)
    solids = [*cabinet(0, 0, 10, 64, 20, 64), box(0, 20, 54, 64, 76, 64, "white"), box(0, 70, 14, 64, 77, 64, "white"), box(1, 77, 15, 63, 79, 63, "graphite"), box(0, 72.6, 13.6, 64, 74, 14.1, "violet", glow=True),
              *[box(x, 20, 15, x + 3, 70, 18, "steel") for x in (0, 61)], box(4, 40, 53.4, 14, 56, 54.2, "screen", glow=True), drum("y", c, 16, (20, 22), "steel", sides=28), box(4, 60, 46, 60, 64, 54, "steel")]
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
    return rig((4, 5, 4), group(solids), ring, layers, head, lamp(8, 77, 50))


RIGS = {"frame_stamper": frame_stamper, "die_bonder": die_bonder, "wire_bonder": wire_bonder, "mold_press": mold_press,
        "trim_tester": trim_tester, "flip_bonder": flip_bonder, "stack_bonder": stack_bonder}
BLOCKS = {
    "frame_stamper_t5": "frame_stamper", "die_bonder_t5": "die_bonder", "wire_bonder_t5": "wire_bonder", "mold_press_t5": "mold_press",
    "trim_tester_t5": "trim_tester", "flip_bonder_t6": "flip_bonder", "stack_bonder_t7": "stack_bonder",
}
CELLS = "shape"
