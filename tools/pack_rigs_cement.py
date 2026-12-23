"""Stations of the cement works, one block to the metre: jaw crusher, ball mills, cyclone preheater,
rotary kiln, grate cooler and precast table. Each is a single workstation meant to stand in a row."""
from pack_rig_kit import box, curve, drum, group, ladder, lamp, puffs, rig, slide, spin
from pack_rigs_chip import RUN, cabinet, console

REST = ["idle", "fault"]


def posts(xs, zs, top):
    return [box(x, 3, z, x + 6, top, z + 6, "gray") for x in xs for z in zs]


def base(w, d):
    return box(0, 0, 0, w, 3, d, "graphite")


def crusher():
    """A hopper feeds a swinging jaw; broken stone leaves on a short belt. 5 x 5 x 5."""
    solids = [
        base(80, 80), box(10, 3, 18, 56, 40, 66, "green_rivet"), box(14, 40, 22, 52, 46, 62, "cast_rivet"),
        box(12, 56, 20, 54, 70, 26, "steel"), box(12, 56, 58, 54, 70, 64, "steel"),
        box(12, 56, 26, 18, 70, 58, "steel"), box(48, 56, 26, 54, 70, 58, "steel"), *posts((14, 46), (22, 56), 56),
        box(56, 8, 30, 78, 12, 54, "graphite"), *cabinet(56, 3, 4, 76, 30, 14), *console(10, 14, 4),
    ]
    wheel = [drum("z", (33, 26, 0), 14, (66, 72), "steel", "cyan", sides=14), box(31, 12, 72, 35, 40, 73, "graphite")]
    turning = group(wheel, spin("z", (33, 26, 66), 1.2), when=RUN)
    still = group(wheel, when=REST)
    chunks = group([box(x, 12, 36, x + 6, 17, 44, "stone") for x in (58, 68)],
                   slide((1, 0, 0), curve(2, [(0, 0), (2, 6)])), when=RUN)
    dust = puffs((33, 70, 42), 8, 3, 3, 3, "smoke", (3, 0))
    return rig((5, 5, 5), group(solids), turning, still, chunks, dust, lamp(70, 30, 9))


def ball_mill(tex, plume):
    """A long drum of steel balls turns on two trunnions, driven by a ring gear. 9 x 5 x 5."""
    y, z = 40, 44
    solids = [
        base(144, 80),
        *[box(x, 3, 22, x + 14, 30, 66, "gray") for x in (12, 112)],
        box(100, 3, 64, 116, 24, 76, "green_rivet"),
        # feed hopper over the inlet trunnion
        box(8, 48, 36, 20, 56, 52, "steel"), box(2, 56, 30, 24, 76, 58, "cast_rivet"), *cabinet(56, 3, 4, 92, 18, 12), *console(66, 12, 4),
        drum("x", (0, y, z), 8, (2, 26), "steel", sides=12), drum("x", (0, y, z), 8, (112, 142), "steel", sides=12),
    ]
    body = [drum("x", (0, y, z), 24, (26, 112), tex, sides=24),
            *[drum("x", (0, y, z), 25.5, (a, a + 4), "steel_rivet", hollow=23, sides=24) for a in (30, 68, 104)],
            drum("x", (0, y, z), 28, (94, 102), "brass", hollow=23, sides=24),
            box(50, y - 25, z - 2, 62, y + 25, z + 2, "steel")]
    turning = group(body, spin("x", (0, y, z), 3), when=RUN)
    still = group(body, when=REST)
    dust = puffs((134, 50, 44), 8, 3, 2.6, 3, plume, (3, 0))
    return rig((9, 5, 5), group(solids), turning, still, dust, lamp(138, 26, 8))


def raw_mill():
    return ball_mill("cast", "smoke")


def finish_mill():
    return ball_mill("white", "puff")


def preheater():
    """Four cyclones stepped up a steel tower; meal falls while the kiln gas climbs. 5 x 14 x 5."""
    solids = [base(80, 80), *posts((6, 68), (16, 68), 196)]
    for i, x in enumerate((24, 50, 24, 50)):
        y = 34 + i * 44
        solids += [
            box(6, y - 4, 16, 74, y, 74, "gray"),
            drum("y", (x, 0, 44), 6, (y, y + 8), "steel", sides=12), drum("y", (x, 0, 44), 11, (y + 8, y + 16), "cast", sides=14),
            drum("y", (x, 0, 44), 16, (y + 16, y + 36), "gray", sides=18),
            drum("y", (x, 0, 44), 17.4, (y + 34, y + 37), "steel_rivet", sides=18),
        ]
    solids += [drum("y", (40, 0, 68), 7, (3, 214), "gray", sides=14), drum("y", (40, 0, 68), 9, (214, 220), "graphite", sides=14),
               *ladder(12, 4, 3, 196), *cabinet(48, 3, 4, 74, 28, 14), *console(20, 14, 4)]
    fire = group([box(32, 12, 58, 48, 26, 59, "fire", glow=True)], when=RUN)
    smoke = puffs((40, 218, 68), 6, 3, 4, 4, "smoke", (0, 2))
    return rig((5, 14, 5), group(solids), fire, smoke, lamp(74, 36, 8))


def kiln():
    """A lined tube turns on three riding rings, fired from a burner hood at the low end. 16 x 6 x 5."""
    y, z = 52, 46
    shell = lambda r, a, b, tex, **k: drum("x", (0, y, z), r, (a, b), tex, sides=24, **k)
    solids = [
        base(256, 80), box(0, 3, 18, 30, 80, 74, "brick"), box(2, 80, 20, 28, 86, 72, "graphite"),
        box(226, 3, 18, 256, 80, 74, "gray"), box(230, 80, 34, 250, 96, 58, "gray"),
        *[box(x, 3, 22, x + 16, 28, 70, "steel_rivet") for x in (56, 120, 188)],
        *cabinet(72, 3, 4, 112, 20, 14), *console(86, 12, 4), drum("y", (8, 0, 77), 2.6, (3, 44), "copper", sides=10),
    ]
    body = [shell(21, 30, 226, "cast"),
            *[shell(24.5, a, a + 8, "steel_rivet", hollow=20) for a in (60, 124, 192)],
            shell(27, 150, 158, "brass", hollow=20)]
    body += [box(150, y - 28, z - 1.2, 158, y + 28, z + 1.2, "brass", turn=("x", 30 * k, (0, y, z))) for k in range(6)]
    turning = group(body, spin("x", (0, y, z), 8), when=RUN)
    still = group(body, when=REST)
    fire = group([box(8, 40, 17.2, 22, 64, 18.2, "fire", glow=True)], when=RUN)
    hatch = group([box(6, 38, 17.6, 24, 66, 18.4, "graphite")])
    haze = puffs((130, 76, 46), 10, 3, 2.4, 3, "puff", (4, 0))
    return rig((16, 6, 5), group(solids), turning, still, hatch, fire, haze, lamp(108, 20, 7))


def cooler():
    """Red clinker walks down a grate under a hood while fans blow from below. 8 x 4 x 5."""
    solids = [
        base(128, 80), box(4, 3, 20, 124, 20, 66, "gray"), box(4, 20, 18, 124, 30, 22, "cast_rivet"),
        box(4, 20, 64, 124, 30, 68, "cast_rivet"), box(0, 20, 22, 6, 56, 64, "brick"),
        *[box(x, 30, z, x + 4, 48, z + 4, "gray") for x in (30, 90) for z in (18, 64)],
        box(28, 48, 18, 96, 56, 68, "gray"), drum("y", (62, 0, 44), 8, (56, 62), "steel", sides=12),
        *cabinet(96, 3, 4, 124, 18, 14), *console(10, 12, 4),
    ]
    fans = []
    for x in (26, 62):
        make = [box(x - 7, 9, 19, x + 7, 11, 20, "bright"), box(x - 1, 3.5, 19, x + 1, 17, 20, "bright")]
        fans += [group(make, spin("z", (x, 10, 19), .6), when=RUN), group(make, when=REST)]
    hot = group([box(x, 20, 26, x + 8, 26, 60, "hot", glow=True) for x in (8, 22, 36)],
                slide((1, 0, 0), curve(2, [(0, 0), (2, 14)])), when=RUN)
    cold = group([box(x, 20, 26, x + 8, 25, 60, "stone") for x in (64, 82, 100)],
                 slide((1, 0, 0), curve(2, [(0, 0), (2, 18)])), when=RUN)
    rest = group([box(x, 20, 26, x + 8, 25, 60, "stone") for x in range(10, 110, 18)], when=REST)
    return rig((8, 4, 5), group(solids), fans, hot, cold, rest, lamp(120, 34, 8))


def caster():
    """A hopper on a gantry pours into forms on a shaking table. 7 x 5 x 5."""
    solids = [
        base(112, 80), box(8, 3, 18, 104, 18, 68, "gray"),
        *[box(x, 18, z, x + 4, 62, z + 4, "white") for x in (6, 102) for z in (14, 68)],
        box(6, 62, 14, 106, 66, 18, "lamp_amber"), box(6, 62, 68, 106, 66, 72, "lamp_amber"),
        *cabinet(66, 3, 4, 100, 16, 14), *console(16, 12, 4),
    ]
    hopper = [box(20, 52, 24, 44, 70, 62, "cast_rivet"), box(26, 46, 34, 38, 52, 52, "steel"),
              box(18, 66, 18, 46, 68, 68, "steel")]
    travel = group(hopper, slide((1, 0, 0), curve(6, [(0, 0), (3, 48), (6, 0)], ease=True)), when=RUN)
    parked = group(hopper, when=REST)
    forms = group([box(x, 18, 24, x + 18, 24, 62, "stone") for x in (16, 40, 64, 84)])
    mix = group([box(x, 24, 27, x + 12, 25, 59, "graphite") for x in (19, 43, 67)], when=RUN)
    return rig((7, 5, 5), group(solids), travel, parked, forms, mix, lamp(108, 30, 10))


RIGS = {"cement_crusher": crusher, "cement_raw_mill": raw_mill, "cement_preheater": preheater,
        "cement_kiln": kiln, "cement_cooler": cooler, "cement_finish_mill": finish_mill, "cement_caster": caster}
BLOCKS = {f"{name}_t3": name for name in RIGS}
CELLS = "spun"
