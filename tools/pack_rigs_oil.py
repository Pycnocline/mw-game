"""The refinery's side branches (rubber reactor, extraction column, paint mixer) and the three
pump jacks: a bronze hand pump, an iron one with a flywheel and a steam-era walking beam."""
from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, spin, swing, wheel
from pack_rigs_chip import RUN, cabinet, console
from pack_rigs_refinery import base, column, deck, ladder


def rubber_reactor():
    """A squat stirred autoclave dropping slabs of rubber onto a table. 6 x 7 x 6."""
    solids = [*base(6, 6), *column(40, 52, 30, 24, 84, "steel_rivet"), *[box(x, 4.6, z, x + 7, 26, z + 7, "gray") for x in (18, 56) for z in (30, 68)],
              *deck(40, 52, 30, 70), *ladder(34, 6, 4.6, 70), box(66, 4.6, 16, 94, 20, 60, "gray"), box(68, 20, 18, 92, 22, 58, "steel"),
              box(68, 36, 46, 92, 44, 58, "graphite"), drum("y", (80, 0, 80), 10, (4.6, 70), "bright", sides=14), box(40, 66, 78, 82, 72, 84, "copper"),
              *cabinet(4, 4.6, 82, 40, 40, 94), *console(76, 26, 4), box(74, 4.6, 4, 92, 22, 10, "gray")]
    stir = group([drum("y", (40, 0, 52), 4, (91, 104), "steel", sides=12), box(24, 98, 49, 56, 102, 55, "lamp_amber")], spin("y", (40, 0, 52), 3), when=RUN)
    motor = group([drum("y", (40, 0, 52), 9, (104, 112), "graphite", "cyan", sides=14)])
    slabs = group([box(70, 22, 22 + 12 * k, 90, 25, 30 + 12 * k, "graphite") for k in range(3)])
    return rig((6, 7, 6), group(solids), stir, motor, slabs, lamp(83, 22, 7))


def extractor():
    """Two slim packed columns joined at head and foot, with a circulating pump. 4 x 12 x 4."""
    solids = [*base(4, 4), *column(20, 36, 12, 16, 180), *column(48, 36, 9, 16, 150, "copper"),
              *[box(x - 3, 4.6, 33, x + 3, 16, 39, "gray") for x in (20, 48)], *deck(20, 36, 12, 96), *ladder(14, 8, 4.6, 96),
              box(20, 184, 34, 52, 192, 38, "steel"), box(48, 150, 34, 52, 192, 38, "steel"), box(20, 24, 46, 52, 30, 52, "copper"),
              *cabinet(40, 4.6, 46, 62, 30, 62), *console(44, 24, 4), box(42, 4.6, 4, 58, 20, 10, "gray")]
    pump = group([drum("x", (0, 14, 20), 7, (30, 42), "green_rivet", "steel", sides=12)])
    fan = group([box(42.4, 6, 18.8, 43.8, 22, 21.2, "bright")], spin("x", (43, 14, 20), .8), when=RUN)
    return rig((4, 12, 4), group(solids), pump, fan, lamp(56, 30, 54))


def paint_mixer():
    """Three open vats with turning paddles and a filling spout over the cans. 6 x 6 x 6."""
    solids = [*base(6, 6), *cabinet(78, 4.6, 60, 94, 40, 92), *console(4, 28, 4), box(2, 4.6, 4, 18, 24, 10, "gray"),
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
