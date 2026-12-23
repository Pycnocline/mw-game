"""Stations of the solar plant, one block to the metre: ingot caster, wafer wire saw, stacked diffusion tubes,
inline film coater, contact printer and panel laminator. Switchgear and desks are the shared cabinets."""

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, slide, spin
from pack_rigs_chip import RUN, cabinet, console


def caster():
    """Sand and coke melt in a square pot under a lifting bell; a finished brick waits on the carriage. 5 x 6 x 5."""
    solids = [box(0, 0, 0, 80, 4, 80, "graphite"), box(1, 4, 1, 79, 4.6, 79, "gray"), box(0, 4, 0, 80, 4.8, 2, "hazard"),
              # four posts and the crown that carries the bell
              *[box(x, 4, z, x + 5, 88, z + 5, "steel") for x in (3, 72) for z in (10, 72)],
              box(1, 86, 8, 79, 91, 79, "graphite"), box(14, 91, 22, 66, 96, 66, "white"),
              # crucible
              box(18, 4.6, 24, 62, 12, 68, "steel_rivet"), box(20, 12, 26, 60, 34, 66, "ceramic"),
              # water-cooled walls behind
              box(8, 4.6, 72, 72, 60, 79, "white"), *[drum("y", (x, 0, 70), 1.6, (4.6, 58), "copper", sides=10) for x in (16, 28, 40, 52, 64)],
              *console(63, 26, 9), box(64, 4.6, 6, 73, 34, 14, "white")]
    bell_lift = slide((0, 1, 0), curve(24, [(0, 0), (17, 0), (19, 14), (22, 14), (24, 0)], ease=True))
    bell = [box(14, 34, 20, 66, 62, 72, "bright"), box(13, 34, 19, 67, 38, 73, "steel_rivet"), box(13, 50, 19, 67, 53, 73, "steel_rivet"),
            box(22, 62, 28, 58, 66, 64, "graphite"), drum("y", (40, 0, 46), 5, (66, 76), "bright", sides=14)]
    window = box(34, 41, 18.6, 46, 48, 19.4, "hot", glow=True)
    glow = group([box(20.6, 34, 26.6, 59.4, 35, 65.4, "hot", glow=True), window], when=RUN)
    brick = [box(24, 12, 5, 56, 14, 22, "graphite"), box(27, 14, 7, 53, 24, 20, "ingot"), box(24, 4.6, 6, 28, 12, 20, "steel"), box(52, 4.6, 6, 56, 12, 20, "steel")]
    return rig((5, 6, 5), group(solids), group(brick), group(bell, bell_lift, when=RUN), group(bell, when=["idle", "fault"]), glow,
               puffs((40, 98, 44), 12, 4, 5, 4, "puff", (2, 1)), lamp(70, 91, 14))


def saw():
    """Two wire webs under a bridge; a pair of bricks is pushed down through them. 5 x 4 x 4."""
    solids = [box(0, 0, 4, 80, 4, 64, "graphite"), box(0, 4, 5, 80, 15, 64, "white"), box(3, 15, 9, 77, 16, 56, "steel"),
              box(0, 15, 56, 80, 60, 64, "white"), box(0, 56, 5, 80, 63, 64, "white"), box(1, 62.5, 6, 79, 64, 63, "graphite"),
              *[box(x, 15, z, x + 4, 56, z + 4, "white") for x in (0, 38, 76) for z in (5, 52)],
              box(0, 58, 4.6, 80, 59, 5.2, "cyan", glow=True), box(4, 6, 4.4, 76, 12, 5.2, "vent_white"), *console(33.5, 30, 6.4)]
    rolls = [drum("z", (x, 26, 0), 5.6, (11, 51), "coil_across", "steel", sides=14) for x in (9, 31, 49, 71)]
    turning = [group([r], spin("z", (x, 26, 31), .8), when=RUN) for r, x in zip(rolls, (9, 31, 49, 71))]
    web = [box(a, 31.4, 13 + 2 * k, b, 31.7, 13.5 + 2 * k, "bright") for a, b in ((9, 31), (49, 71)) for k in range(18)]
    sink = slide((0, 1, 0), curve(12, [(0, 0), (9, -14), (10, -14), (11.4, 0), (12, 0)]))
    load = [b for x in (20, 60) for b in (box(x - 8, 37, 13, x + 8, 48, 49, "ingot"), box(x - 7, 48, 15, x + 7, 51, 47, "graphite"), box(x - 3, 51, 26, x + 3, 58, 36, "steel"))]
    spray = puffs((20, 32, 24), 5, 3, 1.6, 1, "puff", (0, 2)) + puffs((60, 32, 38), 5, 3, 1.6, 1, "puff", (0, 2))
    return rig((5, 4, 4), group(solids), group(web), *turning, group(rolls, when=["idle", "fault"]), group(load, sink), spray, lamp(72, 59, 30))


def diffuser():
    """Five long tubes one above another; a paddle pushes a boat of wafers into each. 9 x 4 x 4."""
    ys = (12, 23, 34, 45)
    solids = [box(0, 0, 0, 144, 4, 64, "graphite"), box(58, 4, 6, 144, 60, 64, "white"), box(58.6, 60, 6.6, 143.4, 64, 63, "graphite"),
              box(0, 4, 50, 58, 60, 64, "white"), box(0, 57, 8, 58, 60, 64, "white"), box(2, 4, 8, 6, 57, 12, "steel"), box(2, 56, 6, 58, 57, 10, "light", glow=True),
              *[box(66 + 26 * k, 8, 5.4, 88 + 26 * k, 54, 6.2, "vent_white") for k in range(3)], box(58, 56, 5.6, 144, 57.4, 6.4, "violet", glow=True),
              *console(124, 34, 6.2), box(20, 4, 40, 54, 6, 50, "gray"),
              *[drum("y", (x, 0, 58), 2.4, (60, 64), "copper", sides=10) for x in (76, 98, 120)]]
    for y in ys:
        solids += [drum("x", (0, y, 30), 5, (54, 58), "steel_rivet", hollow=3.8, sides=16), box(10, y - 5.6, 24, 52, y - 4.8, 36, "gray")]
    heat = group([drum("x", (0, y, 30), 3.8, (56, 57), "hot", sides=14, glow=True) for y in ys], when=RUN)
    boats = []
    for k, y in enumerate(ys):
        part = [box(12, y - 4.6, 27, 50, y - 3.4, 33, "bright"), *[box(20 + 2.4 * n, y - 3.4, 27, 20.8 + 2.4 * n, y + 2, 33, "cyan") for n in range(12)]]
        push = slide((1, 0, 0), curve(16, [(0, 0), (3, 36), (11, 36), (14, 0), (16, 0)], ease=True, phase=4 * k))
        boats.append(group(part, push))
    return rig((9, 4, 4), group(solids), heat, *boats, lamp(136, 60, 12))


def coater():
    """Trays of wafers ride a sealed tunnel; violet plasma burns behind each porthole. 10 x 4 x 4."""
    solids = [box(0, 0, 2, 160, 4, 62, "graphite"), box(0, 4, 10, 160, 14, 54, "gray"), box(24, 14, 8, 136, 44, 56, "white"),
              box(0, 14, 12, 24, 17, 52, "belt"), box(136, 14, 12, 160, 17, 52, "belt"), box(0, 4, 8, 3, 30, 56, "white"), box(157, 4, 8, 160, 30, 56, "white"),
              *[box(x, 13, 7, x + 3, 46, 57, "steel_rivet") for x in (24, 51, 78, 105, 133)],
              *[drum("y", (x, 0, 32), 9, (44, 52), "bright", sides=16) for x in (40, 67, 94, 121)],
              *[drum("y", (x, 0, 32), 4, (52, 60), "steel", sides=12) for x in (40, 67, 94, 121)],
              drum("x", (0, 60, 32), 3.6, (34, 128), "copper", sides=12), box(26, 4, 57, 134, 40, 64, "white"), box(30, 8, 0, 130, 10, 8, "gray"), *console(8, 26, 8.4)]
    ports = [drum("z", (x, 29, 0), 6.4, (6.6, 8.4), "steel", hollow=4.8, sides=14) for x in (40, 67, 94, 121)]
    plasma = group([drum("z", (x, 29, 0), 4.8, (7, 7.8), "violet", sides=14, glow=True) for x in (40, 67, 94, 121)], when=RUN)
    tray = [box(-22, 17, 16, 0, 18, 48, "graphite"), *[box(-20 + 7 * a, 18, 18 + 7 * b, -14.6 + 7 * a, 18.4, 23.4 + 7 * b, "cyan") for a in range(3) for b in range(4)]]
    trays = [group([_moved(s, 23) for s in tray], slide((1, 0, 0), curve(6, [(0, -4), (2, 0), (6, 0)]))),
             group([_moved(s, 159) for s in tray], slide((1, 0, 0), curve(6, [(0, -4), (2, 0), (6, 0)])))]
    return rig((10, 4, 4), group(solids), group(ports), plasma, *trays, lamp(150, 30, 52))


def _moved(solid, dx):
    """The same box further along the line."""
    x0, y0, z0, x1, y1, z1 = solid["box"]
    return {**solid, "box": [x0 + dx, y0, z0, x1 + dx, y1, z1]}


def printer():
    """A four-place round table brings cells under a squeegee that wipes silver paste through a screen. 4 x 3 x 4."""
    c = (32, 0, 32)
    solids = [*cabinet(0, 0, 4, 64, 20, 64), drum("y", c, 27, (20, 21.4), "steel", sides=24), box(0, 20, 54, 64, 48, 64, "white"),
              box(18, 40, 26, 46, 48, 56, "white"), box(18, 38.4, 25.6, 46, 39.6, 26.2, "cyan", glow=True), *console(48, 28, 10), box(49, 20, 9, 58, 26, 14, "gray"),
              *[box(x, 20, 58, x + 2, 34, 60, "steel") for x in (4, 58)], drum("y", (10, 0, 50), 5, (20, 32), "bright", sides=14)]
    places = [box(32 + dx - 6, 21.4, 32 + dz - 6, 32 + dx + 6, 22.2, 32 + dz + 6, "graphite") for dx, dz in ((0, 17), (17, 0), (0, -17), (-17, 0))]
    cells = [box(32 + dx - 5, 22.2, 32 + dz - 5, 32 + dx + 5, 22.6, 32 + dz + 5, "cyan") for dx, dz in ((0, 17), (17, 0), (0, -17), (-17, 0))]
    table = spin("y", c, 12)
    wipe = slide((0, 0, 1), curve(3, [(0, -7), (1.2, 7), (3, -7)], ease=True))
    blade = [box(24, 26, 47, 40, 34, 49, "copper"), box(29, 34, 46, 35, 40, 50, "graphite")]
    frame = [box(22, 25, 39, 42, 26, 41, "bright"), box(22, 25, 53, 42, 26, 55, "bright"), box(22, 25, 41, 24, 26, 53, "bright"), box(40, 25, 41, 42, 26, 53, "bright")]
    return rig((4, 3, 4), group(solids), group(frame), group(places + cells, table, when=RUN), group(places + cells, when=["idle", "fault"]), group(blade, wipe), lamp(58, 48, 58))


def laminator():
    """Glass, cells and frame ride in; a heated lid closes and presses them into one panel. 8 x 3 x 4."""
    solids = [box(0, 0, 6, 128, 3, 60, "graphite"), box(0, 3, 8, 128, 14, 58, "white"), box(0, 14, 10, 128, 16, 56, "belt"), box(0, 14, 6, 128, 17, 10, "steel"), box(0, 14, 56, 128, 17, 60, "steel"),
              box(34, 3, 0, 94, 14, 64, "white"), box(34, 14, 60, 94, 44, 64, "white"), *[box(x, 14, 58, x + 4, 48, 64, "steel") for x in (34, 62, 90)],
              *[drum("y", (x, 0, 61), 2, (14, 42), "bright", sides=10) for x in (48, 80)], *console(58, 9, 3.5), box(36, 11, -.4, 56, 12, 0, "lamp_amber", glow=True)]
    lid = [box(36, 17, 8, 92, 24, 58, "white"), box(35, 17, 7, 93, 19, 59, "steel_rivet"), box(40, 24, 14, 88, 27, 52, "graphite"), *[drum("y", (x, 0, 33), 3, (27, 32), "bright", sides=12) for x in (50, 78)]]
    press = slide((0, 1, 0), curve(8, [(0, 14), (1.4, 14), (2.4, 0), (6.4, 0), (7.4, 14), (8, 14)], ease=True))
    panel = lambda x: [box(x, 16, 14, x + 26, 17, 52, "bright"), *[box(x + 1.6 + 6 * a, 17, 15.6 + 7.2 * b, x + 6.6 + 6 * a, 17.3, 21.8 + 7.2 * b, "cyan") for a in range(4) for b in range(5)]]
    ride = slide((1, 0, 0), curve(8, [(0, -4), (1.4, 0), (8, 0)], ease=True))
    return rig((8, 3, 4), group(solids), group(lid, press, when=RUN), group(lid, slide((0, 1, 0), curve(8, [(0, 14), (8, 14)])), when=["idle", "fault"]),
               group(panel(5), ride), group(panel(97)), lamp(90, 44, 60))


RIGS = {"pv_caster": caster, "pv_saw": saw, "pv_diffuser": diffuser, "pv_coater": coater, "pv_printer": printer, "pv_laminator": laminator}
BLOCKS = {"pv_caster_t5": "pv_caster", "pv_saw_t5": "pv_saw", "pv_diffuser_t5": "pv_diffuser", "pv_coater_t6": "pv_coater",
          "pv_printer_t5": "pv_printer", "pv_printer_t6": "pv_printer", "pv_laminator_t5": "pv_laminator", "pv_laminator_t6": "pv_laminator"}
CELLS = "shape"
