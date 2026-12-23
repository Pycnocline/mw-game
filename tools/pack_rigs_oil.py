"""The refinery's side branches (rubber reactor, extraction column, paint mixer) and the three
pump jacks: a bronze hand pump, an iron one with a flywheel and a steam-era walking beam."""
from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, spin, swing, wheel
from pack_rigs_chip import RUN
from pack_rigs_refinery import WIDE, arm, base, column, deck, way_up


def rubber_reactor():
    """A squat stirred autoclave dropping slabs of rubber onto a table. 6 x 7 x 6."""
    x, z = 48, 50
    solids = [*base(6, 6), *column(x, z, 28, 24, 84, "steel_rivet"), *[box(a, 4.6, b, a + 7, 26, b + 7, "gray") for a in (26, 63) for b in (28, 66)],
              *deck(x, z, 28, 70), *way_up(x, z, 28 + WIDE, 4.6, 70), box(66, 4.6, 16, 94, 20, 60, "gray"), box(68, 20, 18, 92, 22, 58, "steel"),
              box(68, 36, 46, 92, 44, 58, "graphite"), drum("y", (80, 0, 80), 10, (4.6, 66), "bright", sides=14), box(40, 58, 76, 82, 64, 82, "copper")]
    stir = group([drum("y", (x, 0, z), 4, (91, 104), "steel", sides=12), box(x - 16, 98, z - 3, x + 16, 102, z + 3, "lamp_amber")], spin("y", (x, 0, z), 3), when=RUN)
    motor = group([drum("y", (x, 0, z), 9, (104, 112), "graphite", "cyan", sides=14)])
    slabs = group([box(70, 22, 22 + 12 * k, 90, 25, 30 + 12 * k, "graphite") for k in range(3)])
    return rig((6, 7, 6), group(solids), stir, motor, slabs, lamp(83, 22, 7))


def extractor():
    """Two slim packed columns joined at head and foot, a deck round the thicker one. 4 x 12 x 4."""
    x, z = 32, 33
    solids = [*base(4, 4), *column(x, z, 12, 16, 180), arm(x, z, 45, 32, 42, 4.6, 184, 5, "copper"),
              box(x - 3, 4.6, z - 3, x + 3, 16, z + 3, "gray"), *deck(x, z, 12, 96), *way_up(x, z, 12 + WIDE, 4.6, 96),
              arm(x, z, 45, 0, 42, 184, 192, 2.5, "steel"), arm(x, z, 45, 10, 36, 24, 30, 3, "copper")]
    return rig((4, 12, 4), group(solids), lamp(56, 30, 54))


def paint_mixer():
    """Three open vats with turning paddles and a filling spout over the cans. 6 x 6 x 6."""
    solids = [*base(6, 6),
              box(4, 90, 62, 92, 96, 70, "white"), *[box(x, 4.6, 62, x + 5, 90, 70, "white") for x in (4, 87)],
              box(20, 4.6, 6, 80, 14, 26, "graphite"), *[drum("y", (26 + 12 * k, 0, 16), 4.6, (14, 26), "bright", "steel", sides=12) for k in range(5)],
              box(10, 40, 34, 86, 44, 40, "copper"), box(46, 28, 15, 50, 44, 40, "copper")]
    paddles = []
    for x, tint in ((20, "white"), (48, "cyan"), (74, "violet")):
        at = (x, 0, 62)
        solids += [drum("y", at, 13, (4.6, 48), "steel", hollow=11, sides=20), drum("y", at, 11, (40, 42), tint, sides=20),
                   drum("y", at, 3, (70, 90), "graphite", sides=10)]
        paddles.append(group([drum("y", at, 1.6, (34, 70), "bright", sides=8), box(x - 9, 41, 60.8, x + 9, 45, 63.2, "bright")], spin("y", at, 1.6), when=RUN))
    return rig((6, 6, 6), group(solids), paddles, lamp(86, 40, 76))


def rocking(pivot, period, deg):
    return swing("x", pivot, curve(period, [(0, -deg), (period / 2, deg), (period, -deg)], ease=True))


def pump_t1():
    """A bronze lever pump over a wellhead. One block."""
    solids = [box(0, 0, 0, 16, 2, 16, "graphite"), drum("y", (8, 0, 4), 2.6, (2, 8), "copper", sides=10), box(5, 2, 8, 7, 11, 11, "copper"), box(9, 2, 8, 11, 11, 11, "copper")]
    beam = group([box(7, 10, 2, 9, 12, 15, "copper"), box(7.4, 4, 3, 8.6, 11, 5, "steel"), box(6, 9, 13.5, 10, 13, 16, "graphite")], rocking((8, 11, 9.5), 2.4, 14), always=True)
    return rig((1, 1, 1), group(solids), beam)


def pump_t2():
    """An iron pump jack turned by a flywheel. One block."""
    solids = [box(0, 0, 0, 16, 2, 16, "graphite"), drum("y", (8, 0, 3), 2.4, (2, 7), "steel", sides=10), box(4, 2, 7, 6, 12, 10, "steel"), box(10, 2, 7, 12, 12, 10, "steel"),
              box(5, 2, 12, 11, 6, 16, "gray")]
    beam = group([box(7, 11, 1.5, 9, 13, 14, "graphite"), box(7.3, 5, 2, 8.7, 12, 4, "bright"), box(6.4, 8, 1, 9.6, 14, 3, "lamp_amber")], rocking((8, 12, 8.5), 2, 13), when=RUN)
    rest = group([box(7, 11, 1.5, 9, 13, 14, "graphite"), box(7.3, 5, 2, 8.7, 12, 4, "bright"), box(6.4, 8, 1, 9.6, 14, 3, "lamp_amber")], when=["idle", "fault"])
    fly = group(wheel("x", (13.5, 6, 13), 4.6, (12.6, 14.4), "steel", "graphite"), spin("x", (13.5, 6, 13), 2), when=RUN)
    stopped = group(wheel("x", (13.5, 6, 13), 4.6, (12.6, 14.4), "steel", "graphite"), when=["idle", "fault"])
    return rig((1, 1, 1), group(solids), beam, rest, fly, stopped, lamp(2, 2, 14))


def pump_t3():
    """A steam-era walking beam: boiler at the back, horsehead over the well. 3 x 4 x 5."""
    solids = [box(0, 0, 0, 48, 3, 80, "graphite"), drum("y", (24, 0, 10), 6, (3, 16), "steel", sides=14), drum("y", (24, 0, 10), 2, (16, 26), "bright", sides=8),
              *[box(x, 3, z, x + 4, 52, z + 5, "green_rivet") for x in (14, 30) for z in (32, 44)], box(14, 52, 32, 34, 56, 49, "graphite"),
              drum("x", (0, 16, 67), 11, (6, 34), "copper", "steel", sides=16), box(8, 3, 58, 32, 8, 76, "gray"),
              drum("y", (20, 0, 72), 4, (24, 58), "graphite", sides=10), drum("y", (20, 0, 72), 5, (58, 61), "steel", hollow=3, sides=10)]
    def beam():
        return [box(20, 56, 8, 28, 64, 70, "green_rivet"), box(19, 44, 6, 29, 68, 13, "lamp_amber"), box(23, 20, 8.5, 25, 50, 10.5, "bright"),
                box(17, 46, 66, 31, 64, 78, "graphite")]
    moving = group(beam(), rocking((24, 58, 40), 3, 10), when=RUN)
    still = group(beam(), when=["idle", "fault"])
    fly = group(wheel("x", (40, 18, 56), 13, (37, 41), "steel", "graphite", thick=3), spin("x", (40, 18, 56), 3), when=RUN)
    stopped = group(wheel("x", (40, 18, 56), 13, (37, 41), "steel", "graphite", thick=3), when=["idle", "fault"])
    return rig((3, 4, 5), group(solids), moving, still, fly, stopped, puffs((20, 64, 72), 9, 3, 2.4, 3, "puff", (0, 3)), lamp(4, 3, 4))


RIGS = {"refinery_rubber": rubber_reactor, "refinery_extractor": extractor, "refinery_paint": paint_mixer,
        "pump_rig_1": pump_t1, "pump_rig_2": pump_t2, "pump_rig_3": pump_t3}
BLOCKS = {
    "refinery_rubber_reactor_t4": "refinery_rubber", "refinery_extractor_t4": "refinery_extractor",
    "refinery_paint_mixer_t4": "refinery_paint", "pump_rig_t1": "pump_rig_1", "pump_rig_t2": "pump_rig_2", "pump_rig_t3": "pump_rig_3",
}
CELLS = "shape"
