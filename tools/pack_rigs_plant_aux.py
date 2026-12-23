"""Process equipment any plant may stand beside its work stations: a fired heater, an air cooler
and a pump set. 加热炉、冷凝器和泵组，和控制柜一样是各厂通用的配套。"""
from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, spin

RUN = ["run"]


def furnace():
    """A box heater on a concrete plinth: burner windows, coil headers and a stack. 3 x 5 x 3."""
    solids = [box(0, 0, 0, 48, 4, 48, "graphite"), box(4, 4, 6, 44, 40, 42, "white"), box(3, 14, 5, 45, 16, 43, "gray"), box(3, 30, 5, 45, 32, 43, "gray"),
              box(2, 40, 4, 46, 44, 44, "graphite"), box(12, 44, 14, 36, 52, 34, "gray"), drum("y", (24, 0, 24), 7, (52, 76), "gray", "graphite", sides=16),
              drum("y", (24, 0, 24), 8.4, (76, 80), "graphite", hollow=5, sides=16), drum("x", (0, 22, 3), 2.4, (2, 46), "copper", sides=10),
              drum("x", (0, 34, 3), 2.4, (2, 46), "copper", sides=10), *[box(x, 6, 4.8, x + 8, 12, 6.2, "graphite") for x in (8, 20, 32)]]
    fire = group([box(x, 7, 4.2, x + 6, 11, 5, "hot", glow=True) for x in (9, 21, 33)], when=RUN)
    return rig((3, 5, 3), group(solids), fire, puffs((24, 80, 24), 8, 3, 3, 4, "puff", (4, 2)), lamp(42, 44, 8))


def cooler():
    """An air-cooled exchanger on legs: a finned tube bank with two fans turning on top. 4 x 3 x 3."""
    solids = [box(0, 0, 0, 64, 3, 48, "graphite"), *[box(x, 3, z, x + 4, 30, z + 4, "gray") for x in (3, 30, 57) for z in (5, 39)],
              box(2, 28, 4, 62, 36, 44, "steel"), *[box(x, 29, 3.4, x + 1.4, 35, 4.2, "graphite") for x in range(6, 60, 4)],
              drum("z", (6, 24, 0), 3, (2, 46), "copper", sides=10), drum("z", (58, 24, 0), 3, (2, 46), "copper", sides=10),
              *[drum("y", (x, 0, 24), 13, (36, 43), "bright", hollow=11.4, sides=20) for x in (18, 46)]]
    fans = [group([box(x - 11, 39, 22.6, x + 11, 40, 25.4, "graphite"), box(x - 1.4, 39, 13, x + 1.4, 40, 35, "graphite"),
                   drum("y", (x, 0, 24), 2.6, (38, 42), "gray", sides=10)], spin("y", (x, 40, 24), .9, phase), when=RUN) for x, phase in ((18, 0), (46, .3))]
    still = [group([box(x - 11, 39, 22.6, x + 11, 40, 25.4, "graphite"), box(x - 1.4, 39, 13, x + 1.4, 40, 35, "graphite")], when=["idle", "fault"]) for x in (18, 46)]
    return rig((4, 3, 3), group(solids), fans, still, lamp(61, 36, 8))


def pump():
    """Two centrifugal pumps and their motors on one skid, with suction and discharge piping. 3 x 2 x 2."""
    solids = [box(0, 0, 0, 48, 3, 32, "graphite"), drum("x", (0, 24, 27), 2.8, (2, 46), "copper", sides=10)]
    turning = []
    for x in (13, 35):
        solids += [box(x - 7, 3, 4, x + 7, 6, 28, "gray"), drum("z", (x, 13, 0), 7, (5, 11), "green_rivet", "steel", sides=16),
                   drum("z", (x, 13, 0), 5.4, (15, 27), "graphite", "steel", sides=14), *[box(x - 6, 8, z, x + 6, 18, z + 1, "gray") for z in (18, 21, 24)],
                   box(x - 1.6, 18, 7, x + 1.6, 26, 10, "copper"), box(x - 1.6, 22.4, 8, x + 1.6, 25.6, 28, "copper")]
        turning.append(group([drum("z", (x, 13, 0), 2.2, (11, 15), "bright", sides=8), box(x - 3.4, 12.2, 12, x + 3.4, 13.8, 14, "lamp_amber")],
                             spin("z", (x, 13, 13), .5), when=RUN))
        turning.append(group([drum("z", (x, 13, 0), 2.2, (11, 15), "bright", sides=8)], when=["idle", "fault"]))
    return rig((3, 2, 2), group(solids), turning, lamp(45, 3, 3))


RIGS = {"plant_furnace": furnace, "plant_cooler": cooler, "plant_pump": pump}
BLOCKS = {name: name for name in RIGS}
CELLS = "shape"
