"""Stations of the copper plant, one block to the metre: flash smelting shaft and settler, converter,
anode furnace and casting wheel, electrolysis cell, rod caster, wire mill, plate mill, foil drum
and busbar press. Each station is placed on its own, so the line is as long as it is built."""
import math

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, slide, spin, sparks
from pack_rigs_chip import RUN, cabinet, console


def plinth(w, d):
    return [box(0, 0, 0, w, 4, d, "graphite"), box(2, 4, 2, w - 2, 4.6, d - 2, "gray")]


def bands(c, r, heights, tex="steel_rivet"):
    """Riveted hoops round an upright vessel."""
    return [drum("y", c, r + 2, (h, h + 4), tex, hollow=r, sides=20) for h in heights]


def shaft():
    """The reaction shaft: a tall brick-lined tower fed from a hopper at its crown. 6 x 10 x 6."""
    c = (48, 0, 48)
    solids = plinth(96, 96) + [
        drum("y", c, 30, (4.6, 112), "copper", sides=20), *bands(c, 30, (14, 44, 76, 106)),
        drum("y", c, 18, (112, 132), "bright", sides=16), drum("y", c, 26, (132, 148), "steel", sides=16),
        drum("y", c, 6, (148, 160), "graphite", sides=10),
        *[box(x, 4.6, z, x + 6, 132, z + 6, "white") for x in (6, 84) for z in (6, 84)],
        box(6, 130, 6, 90, 134, 12, "white"), box(6, 130, 84, 90, 134, 90, "white"),
        box(36, 22, 14, 60, 46, 20, "graphite"), box(40, 26, 13, 56, 42, 14.4, "hot", glow=True),
        *cabinet(62, 4.6, 4, 94, 40, 18), *console(66, 26, 4),
    ]
    return rig((6, 10, 6), group(solids), puffs((48, 158, 48), 2, 3, 3, 3, "puff", (1, 0)), lamp(12, 134, 10))


def settler():
    """The settler: a long low hearth where matte sinks and slag floats off. 10 x 5 x 6."""
    solids = plinth(160, 96) + [
        box(8, 4.6, 16, 152, 44, 80, "copper"), box(12, 44, 20, 148, 52, 76, "gray"),
        *[box(x, 4.6, 12, x + 6, 56, 84, "steel_rivet") for x in (10, 44, 80, 116, 144)],
        # taphole launders: matte to the west, slag to the east
        box(18, 4.6, 4, 40, 16, 16, "graphite"), box(120, 4.6, 4, 142, 24, 16, "graphite"),
        drum("y", (130, 0, 48), 10, (52, 80), "bright", sides=14),
        *[box(x, 20, 14.6, x + 14, 34, 16, "graphite") for x in (56, 92)],
        *[box(x + 2, 22, 14, x + 12, 32, 15, "hot", glow=True) for x in (56, 92)],
        *console(64, 6, 12),
    ]
    melt = group([box(20, 16, 5, 38, 17.4, 15, "hot", glow=True), box(122, 24, 5, 140, 25.4, 15, "lamp_amber", glow=True)], when=RUN)
    return rig((10, 5, 6), group(solids), melt, lamp(20, 60, 48))


def converter():
    """A horizontal converter on rollers under its hood, blowing air through the melt. 8 x 8 x 6."""
    axle = (64, 44, 48)
    solids = plinth(128, 96) + [
        *[box(x, 4.6, 24, x + 14, 26, 72, "gray") for x in (16, 98)],
        drum("x", axle, 30, (12, 116), "copper", "steel", sides=20),
        *[drum("x", axle, 32, (x, x + 6), "steel_rivet", hollow=29, sides=20) for x in (22, 100)],
        drum("x", axle, 8, (2, 12), "graphite", sides=10), drum("x", axle, 8, (116, 126), "graphite", sides=10),
        # mouth and hood
        box(48, 72, 36, 80, 80, 60, "graphite"), box(40, 96, 28, 88, 108, 68, "white"), box(52, 108, 40, 76, 128, 56, "gray"),
        box(4, 4.6, 80, 10, 100, 86, "gray"), box(4, 100, 40, 10, 106, 86, "gray"), box(10, 100, 40, 40, 106, 46, "gray"),
        *cabinet(2, 4.6, 4, 34, 36, 18), *console(8, 22, 4),
    ]
    melt = group([box(52, 79, 40, 76, 80.6, 56, "hot", glow=True)], when=RUN)
    blow = sparks((64, 84, 48), 2, .2, 16, "spark", 8, 1.2, 10)
    return rig((8, 8, 6), group(solids), melt, blow, lamp(116, 4.6, 8))


def anode_furnace():
    """The rotary refining furnace with its burner and tapping spout. 8 x 6 x 6."""
    axle = (60, 42, 50)
    solids = plinth(128, 96) + [
        *[box(x, 4.6, 26, x + 12, 24, 74, "gray") for x in (14, 90)],
        drum("x", axle, 28, (8, 112), "steel", "copper", sides=20),
        *[drum("x", axle, 30, (x, x + 6), "steel_rivet", hollow=27, sides=20) for x in (18, 92)],
        box(112, 30, 40, 126, 54, 60, "graphite"), drum("x", (0, 42, 50), 4, (112, 128), "copper", sides=10),
        box(46, 26, 16, 74, 34, 24, "graphite"), box(54, 22, 4, 66, 28, 18, "graphite"),
        drum("y", (30, 0, 50), 8, (68, 96), "gray", sides=12),
        *cabinet(96, 4.6, 4, 126, 34, 18), *console(102, 20, 4),
    ]
    pour = group([box(56, 28, 5, 64, 29.4, 17, "hot", glow=True), box(58, 6, 4, 62, 28, 7, "hot", glow=True)], when=RUN)
    fire = group([box(110, 36, 44, 112.6, 48, 56, "hot", glow=True)], when=RUN)
    return rig((8, 6, 6), group(solids), pour, fire, lamp(8, 4.6, 8))


def anode_wheel():
    """The casting wheel: a turntable of moulds with a ladle pouring over its rim. 8 x 3 x 8."""
    c = (64, 0, 64)
    solids = plinth(128, 128) + [
        drum("y", c, 16, (4.6, 18), "gray", sides=16),
        box(56, 4.6, 0, 72, 40, 10, "white"), box(58, 40, 2, 70, 46, 34, "steel"), box(56, 34, 26, 72, 40, 38, "graphite"),
        *cabinet(2, 4.6, 4, 26, 32, 22), *console(8, 18, 4),
        box(104, 4.6, 4, 126, 14, 26, "gray"),
        *[box(106, 14 + 2 * k, 6, 124, 15.4 + 2 * k, 24, "copper") for k in range(5)],
    ]
    disc = [drum("y", c, 52, (18, 24), "steel", hollow=14, sides=24)]
    for n in range(12):
        disc.append(box(58, 24, 16, 70, 27, 34, "graphite", up="copper", turn=("y", 30 * n, c)))
    turn = group(disc, spin("y", c, 12), when=RUN)
    still = group(disc, when=["idle", "fault"])
    pour = group([box(62, 28, 24, 66, 42, 28, "hot", glow=True)], when=RUN)
    return rig((8, 3, 8), group(solids), turn, still, pour, lamp(14, 32, 12))


def cell():
    """One electrolysis cell: a tank of green liquor with its plates hanging from the bus bars. 3 x 2 x 6."""
    solids = [
        box(0, 0, 0, 48, 4, 96, "graphite"),
        box(2, 4, 2, 46, 26, 6, "gray"), box(2, 4, 90, 46, 26, 94, "gray"),
        box(2, 4, 6, 6, 26, 90, "gray"), box(42, 4, 6, 46, 26, 90, "gray"),
        box(6, 4, 6, 42, 22, 90, "cyan"),
        box(0, 26, 0, 4, 30, 96, "copper"), box(44, 26, 0, 48, 30, 96, "copper"),
        *[box(2, 28, z, 46, 31, z + 2, "steel") for z in range(10, 88, 10)],
        *[box(9, 18, z - .5, 39, 32, z + 2.5, "copper") for z in range(10, 88, 10)],
        box(18, 8, .6, 30, 20, 2.2, "white"), box(19, 10, .2, 29, 18, .8, "screen", glow=True),
    ]
    fizz = puffs((24, 22, 48), 16, 3, 2, 1.6, "puff", (0, 1))
    return rig((3, 2, 6), group(solids), fizz)


def rod_caster():
    """Cathodes drop into a shaft furnace and leave as a bright bar over the casting wheel. 12 x 5 x 4."""
    wheel_at = (92, 30, 0)
    solids = plinth(192, 64) + [
        drum("y", (30, 0, 32), 22, (4.6, 66), "steel", sides=16), *bands((30, 0, 32), 22, (14, 52)),
        box(16, 66, 18, 44, 80, 46, "bright"),
        box(20, 18, 8, 40, 36, 12, "graphite"), box(23, 21, 7, 37, 33, 8.6, "hot", glow=True),
        box(52, 36, 26, 92, 42, 38, "graphite"),
        box(86, 4.6, 38, 98, 30, 46, "gray"),
        box(122, 4.6, 24, 182, 18, 40, "gray"), box(130, 18, 20, 148, 34, 44, "white"), box(158, 18, 20, 176, 34, 44, "white"),
        *cabinet(54, 4.6, 4, 82, 30, 16), *console(60, 18, 4),
    ]
    rim = [drum("z", wheel_at, 22, (24, 38), "copper", hollow=14, sides=20), drum("z", wheel_at, 4, (22, 40), "bright", sides=8),
           box(78, 29, 30, 106, 31, 32, "steel"), box(91, 16, 30, 93, 44, 32, "steel")]
    turn = group(rim, spin("z", wheel_at, 5), when=RUN)
    still = group(rim, when=["idle", "fault"])
    bar = group([box(108, 18, 29, 190, 21, 35, "hot", glow=True)], when=RUN)
    return rig((12, 5, 4), group(solids), turn, still, bar, lamp(184, 18, 8))


def stands(xs, y, r, tex="steel"):
    """A row of roll stands: two side frames and a pair of turning rolls at each."""
    frames, turning, still = [], [], []
    for n, x in enumerate(xs):
        frames += [box(x - 9, 4.6, 12, x + 9, y + 22, 18, "white"), box(x - 9, 4.6, 46, x + 9, y + 22, 52, "white"),
                   box(x - 9, y + 22, 12, x + 9, y + 26, 52, "graphite")]
        for k, at in enumerate(((x, y - r - 1, 0), (x, y + r + 1, 0))):
            make = [drum("z", at, r, (18, 46), tex, "graphite", sides=16), box(at[0] - .8, at[1] - r - .2, 17.6, at[0] + .8, at[1] + r + .2, 18.4, "graphite")]
            turning.append(group(make, spin("z", at, -2 if k else 2), when=RUN))
            still += make
    return frames, [*turning, group(still, when=["idle", "fault"])]


def wire_mill():
    """Rod thinning through a train of capstans onto a spool. 8 x 2 x 4."""
    solids = plinth(128, 64) + [box(8, 4.6, 26, 92, 20, 40, "gray"), box(4, 20, 30, 92, 21.4, 34, "copper"),
                                box(100, 4.6, 18, 106, 34, 46, "white"), *cabinet(10, 4.6, 4, 38, 30, 14), *console(16, 18, 4)]
    groups = []
    for n, x in enumerate((26, 48, 70)):
        at = (x, 28, 0)
        make = [drum("z", at, 8 - n, (26, 40), "bright", "steel", sides=14), box(x - .8, 19 + n, 25.6, x + .8, 37 - n, 26.4, "graphite")]
        groups += [group(make, spin("z", at, 2 - .5 * n), when=RUN), group(make, when=["idle", "fault"])]
    spool = (112, 30, 0)
    reel = [drum("z", spool, 14, (20, 24), "graphite", sides=16), drum("z", spool, 14, (40, 44), "graphite", sides=16),
            drum("z", spool, 9, (24, 40), "copper", sides=16), box(111, 17, 19.4, 113, 43, 20.2, "steel")]
    groups += [group(reel, spin("z", spool, 1.5), when=RUN), group(reel, when=["idle", "fault"])]
    return rig((8, 2, 4), group(solids), *groups, lamp(122, 4.6, 8))


def plate_mill():
    """Ingots roll flat between two stands. 8 x 4 x 4."""
    frames, rolls = stands((44, 84), 30, 8)
    solids = plinth(128, 64) + frames + [box(2, 4.6, 20, 34, 24, 44, "gray"), box(94, 4.6, 20, 126, 24, 44, "gray"),
                                         box(4, 24, 22, 22, 32, 42, "copper"), box(96, 24, 20, 124, 25.4, 44, "copper"),
                                         *console(56, 8, 8)]
    sheet = group([box(24, 29.4, 22, 100, 30.8, 42, "copper")])
    return rig((8, 4, 4), group(solids), sheet, *rolls, lamp(118, 25.4, 10))


def foil_drum():
    """A broad drum turning in a bath peels off foil and winds it up. 6 x 4 x 5."""
    at, spool = (34, 30, 0), (78, 52, 0)
    solids = plinth(96, 80) + [box(6, 4.6, 14, 62, 18, 66, "gray"), box(10, 18, 18, 58, 20, 62, "cyan"),
                               box(6, 18, 10, 14, 42, 16, "white"), box(54, 18, 10, 62, 42, 16, "white"),
                               box(72, 4.6, 16, 84, 52, 22, "white"), box(72, 4.6, 58, 84, 52, 64, "white"),
                               box(34, 54, 22, 78, 54.8, 58, "copper"), *cabinet(66, 4.6, 66, 94, 40, 78), *console(16, 8, 14)]
    body = [drum("z", at, 24, (18, 62), "bright", "steel", sides=24), box(33, 6, 17.4, 35, 54, 18.2, "graphite")]
    reel = [drum("z", spool, 11, (22, 58), "copper", "graphite", sides=16), box(77, 40, 21.4, 79, 64, 22.2, "graphite")]
    groups = [group(body, spin("z", at, 8), when=RUN), group(body, when=["idle", "fault"]),
              group(reel, spin("z", spool, 4), when=RUN), group(reel, when=["idle", "fault"])]
    return rig((6, 4, 5), group(solids), *groups, lamp(90, 4.6, 8))


def busbar_press():
    """A heavy ram squeezes bar stock into bus bars and stacks them. 8 x 5 x 4."""
    solids = plinth(128, 64) + [
        box(36, 4.6, 14, 76, 24, 50, "gray"), box(36, 4.6, 8, 46, 76, 14, "white"), box(66, 4.6, 8, 76, 76, 14, "white"),
        box(36, 4.6, 50, 46, 76, 56, "white"), box(66, 4.6, 50, 76, 76, 56, "white"), box(36, 68, 8, 76, 80, 56, "graphite"),
        box(2, 4.6, 24, 36, 22, 40, "gray"), box(4, 22, 29, 36, 26, 35, "copper"),
        box(78, 4.6, 16, 126, 14, 48, "graphite"),
        *[box(82, 14 + 3 * k, 20 + 2 * (k % 2), 122, 16.4 + 3 * k, 40 + 2 * (k % 2), "copper") for k in range(4)],
        *console(50, 8, 14),
    ]
    ram = group([box(46, 42, 20, 66, 68, 44, "steel"), box(44, 38, 18, 68, 42, 46, "bright")],
                slide((0, 1, 0), curve(2, [(0, 0), (.6, -13), (1, -13), (2, 0)], ease=True)), when=RUN)
    rest = group([box(46, 42, 20, 66, 68, 44, "steel"), box(44, 38, 18, 68, 42, 46, "bright")], when=["idle", "fault"])
    return rig((8, 5, 4), group(solids), ram, rest, lamp(120, 26, 8))


RIGS = {"copper_flash_shaft": shaft, "copper_flash_settler": settler, "copper_converter": converter,
        "copper_anode_furnace": anode_furnace, "copper_anode_wheel": anode_wheel, "copper_cell": cell,
        "copper_rod_caster": rod_caster, "copper_wire_mill": wire_mill, "copper_plate_mill": plate_mill,
        "copper_foil_drum": foil_drum, "copper_busbar_press": busbar_press}
BLOCKS = {name + "_t4": name for name in RIGS}
CELLS = "shape"
