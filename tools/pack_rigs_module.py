"""Parts every factory shares: a machine is a row of work stations with these standing against it.
控制柜、配电柜和上下料台，各厂的工位旁边都摆同一套。"""
from pack_rig_kit import box, curve, drum, group, lamp, rig, slide
from pack_rigs_chip import cabinet

RUN = ["run"]


def control():
    """An operator's cabinet: a mimic screen over a sloping button board. 2 x 3 x 1."""
    solids = [*cabinet(1, 0, 5, 31, 46, 15, "white"), box(3, 24, 3.6, 29, 40, 5.2, "graphite"), box(4, 25, 3.2, 28, 39, 3.8, "screen", glow=True),
              box(2, 17, .6, 30, 19, 5.2, "gray", up="board"), box(3, 12, 2.4, 29, 17, 5.2, "graphite"), box(1, 42, 4.6, 31, 43, 5.2, "cyan", glow=True)]
    solids += [drum("z", (6 + 5 * k, 14.5, 0), 1.2, (1.6, 2.6), c, sides=10, glow=k < 2) for k, c in enumerate(("lamp_green", "lamp_amber", "red", "gray", "gray"))]
    solids += [box(4 + 9 * k, 5, 4.6, 11 + 9 * k, 11, 5.2, "vent") for k in range(3)]
    return rig((2, 3, 1), group(solids), lamp(26, 45, 10))


def power():
    """Three switchgear doors with meters and a duct that carries the cables up. 3 x 3 x 1."""
    solids = [*cabinet(0, 0, 3, 48, 42, 15, "gray"), box(18, 42, 5, 30, 48, 13, "steel"), box(0, 3, 2.4, 48, 5, 3.1, "hazard")]
    for k in range(3):
        x = 16 * k
        solids += [box(x + 2, 30, 2.4, x + 14, 37, 3.1, "graphite"), box(x + 3, 31, 2, x + 9, 36, 2.6, "screen", glow=True), box(x + 10.4, 32, 1.8, x + 12.6, 35, 2.6, "lamp_green", glow=True),
                   box(x + 2, 8, 2.5, x + 14, 14, 3.1, "vent"), box(x + 6, 19, 1.4, x + 10, 25, 2.6, "graphite"), box(x + 7.2, 21, .4, x + 8.8, 26, 1.5, "red")]
    return rig((3, 3, 1), group(solids))


def loader():
    """A pallet table under a small gantry whose hoist brings stock down and takes it up again. 4 x 4 x 4."""
    t = 8.0
    solids = [box(0, 0, 0, 64, 3, 64, "graphite"), box(0, 3, 0, 64, 3.4, 2, "hazard"), *[box(x, 3, z, x + 4, 60, z + 4, "lamp_amber") for x in (1, 59) for z in (3, 57)],
              *[box(1, 58, z, 63, 63, z + 4, "lamp_amber") for z in (3, 57)], box(8, 3, 10, 56, 12, 54, "gray"), box(7, 12, 9, 57, 13.6, 55, "graphite", up="belt")]
    solids += [box(x, 13.6, z, x + 18, 15.4, z + 18, "timber") for x, z in ((10, 12), (10, 34), (36, 34))]
    solids += [box(11 + .5 * (n % 2), 15.4 + 2.2 * n, z + 1, 27, 17 + 2.2 * n, z + 17, "bright") for z in (12, 34) for n in range(5)]
    solids += [box(37, 15.4, 35, 53, 27, 51, "green", up="graphite")]
    along = slide((0, 0, 1), curve(t, [(0, 0), (1, 0), (3, 22), (5, 22), (7, 0), (t, 0)], ease=True))
    drop = slide((0, 1, 0), curve(t, [(0, -16), (1, 0), (3, 0), (3.8, -8), (4.4, -8), (5, 0), (7, 0), (t, -16)], ease=True))
    trolley = group([box(5, 58, 16, 59, 61.5, 26, "gray"), box(38, 54, 15, 52, 58, 27, "graphite")], along)
    hook = group([box(44.4, 40, 20.4, 45.6, 56, 21.6, "steel"), box(36, 37, 13, 54, 40, 29, "graphite"), box(38, 31, 15, 52, 37, 27, "bright")], drop, along)
    return rig((4, 4, 4), group(solids), trolley, hook, lamp(61, 60, 5))


RIGS = {"plant_control": control, "plant_power": power, "plant_loader": loader}
BLOCKS = {"plant_control": "plant_control", "plant_power": "plant_power", "plant_loader": "plant_loader"}
