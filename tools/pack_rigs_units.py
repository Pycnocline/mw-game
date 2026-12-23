"""The parts of the large power plant units that are placed one by one (`PlantPart` in mw-structure).

Each stands on its own block and is drawn above it, so it can be told apart from the plating from across
the hall. Placing a block does not take more cells: these are drawings only."""
from pack_rig_kit import box, drum, group, rig


def base(tex="steel_rivet"):
    """The block itself: the hatch plate with a coloured collar."""
    return [box(0, 0, 0, 16, 14, 16, "steel_rivet"), box(0, 14, 0, 16, 16, 16, tex)]


def post(x, z, r, y0, y1, tex, cap="graphite"):
    return drum("y", (x, 0, z), r, (y0, y1), tex, cap=cap, sides=14)


def deck(tex):
    """A skid three blocks square on top of the casing, over the block itself."""
    return [box(16, 0, 0, 32, 14, 16, "steel_rivet"), box(16, 14, 0, 32, 16, 16, tex),
            box(1, 16, 1, 47, 19, 47, "graphite"), box(2, 19, 2, 46, 20, 46, tex)]


def big(solids):
    return rig((3, 3, 3), group(solids))


def hp_casing():
    """A steam chest across the cylinder with two tall valve spindles."""
    top = [drum("x", (0, 29, 24), 10, (4, 44), "brass", cap="bright", sides=20)]
    for x in (13, 35):
        top += [post(x, 24, 4, 36, 45, "bright"), drum("y", (x, 0, 24), 8, (45, 48), "red", sides=16)]
    return big(deck("brass") + top)


def lp_casing():
    """A wide exhaust hood with its rupture disc."""
    top = [box(5, 20, 5, 43, 30, 43, "white"), post(24, 24, 17, 30, 36, "white", "hazard"), post(24, 24, 7, 36, 41, "red")]
    top += [post(x, z, 3, 30, 34, "bright") for x in (9, 39) for z in (9, 39)]
    return big(deck("white") + top)


def generator():
    """A finned cooler and three tall bushings."""
    top = [box(7, 20, 7, 41, 33, 41, "graphite")] + [box(4, y, 4, 44, y + 1.5, 44, "cyan") for y in (22, 26, 30)]
    for x in (13, 24, 35):
        top += [post(x, 24, 3, 33, 47, "white"), post(x, 24, 4.6, 39, 41.5, "copper")]
    return big(deck("cyan") + top)


def exciter():
    """A brush box around a copper slip ring."""
    top = [post(8, 8, 6, 16, 19, "graphite"), post(8, 8, 5, 19, 27, "copper", "brass"), post(8, 8, 6.5, 27, 30, "graphite"),
           box(1, 20, 6, 3, 28, 10, "lamp_amber"), box(13, 20, 6, 15, 28, 10, "lamp_amber")]
    return rig((1, 2, 1), group(base("copper") + top))


def rod_drive():
    """Guide tubes standing in a row under a tie plate."""
    top = [post(x, z, 1.4, 16, 44, "bright") for x in (3, 8, 13) for z in (4, 12)]
    top += [post(x, z, 2.2, 38, 46, "red") for x in (3, 8, 13) for z in (4, 12)]
    top += [box(1, 28, 2, 15, 30, 14, "hazard")]
    return rig((1, 3, 1), group(base("hazard") + top))


def refueler():
    """A mast with a jib and a grapple."""
    top = [post(8, 8, 3, 16, 44, "hazard", "gray"), box(1, 42, 6, 15, 45, 10, "hazard"), box(2, 30, 7.5, 3, 42, 8.5, "bright"),
           box(1, 26, 6, 4, 30, 10, "graphite")]
    return rig((1, 3, 1), group(base("hazard") + top))


def cooling_pump():
    """A round pump casing with its motor standing on it."""
    top = [post(8, 8, 7.5, 16, 22, "cyan", "gray"), post(8, 8, 4.5, 22, 34, "gray", "bright"), post(8, 8, 2, 34, 37, "brass")]
    return rig((1, 3, 1), group(base("cyan") + top))


def hoist():
    """A small gantry with a cable drum."""
    top = [box(x, 16, 6, x + 2, 36, 10, "hazard") for x in (1, 13)]
    top += [box(1, 36, 5, 15, 39, 11, "hazard"), drum("x", (0, 33, 8), 3.5, (4, 12), "graphite", cap="bright", sides=12),
            box(7.5, 20, 7.5, 8.5, 30, 8.5, "bright"), box(6, 17, 6, 10, 20, 10, "graphite")]
    return rig((1, 3, 1), group(base("hazard") + top))


def crane():
    """A slewing crane mast with a counterweight."""
    top = [post(8, 8, 2.6, 16, 56, "lamp_amber", "gray"), box(0, 52, 6.5, 16, 55, 9.5, "lamp_amber"), box(11, 47, 5, 16, 52, 11, "graphite"),
           box(1.5, 34, 7.5, 2.5, 52, 8.5, "bright"), box(0.5, 30, 6, 3.5, 34, 10, "red")]
    return rig((1, 4, 1), group(base("lamp_amber") + top))


RIGS = {"unit_hp_casing": hp_casing, "unit_lp_casing": lp_casing, "unit_generator": generator, "unit_exciter": exciter,
        "unit_rod_drive": rod_drive, "unit_refueler": refueler, "unit_cooling_pump": cooling_pump, "unit_hoist": hoist, "unit_crane": crane}
BLOCKS = {"turbine_hp_casing_t6": "unit_hp_casing", "turbine_lp_casing_t6": "unit_lp_casing",
          "turbine_generator_t6": "unit_generator", "turbine_exciter_t6": "unit_exciter", "pool_rod_drive_t6": "unit_rod_drive",
          "pool_refueler_t6": "unit_refueler", "basin_cooling_pump_t6": "unit_cooling_pump", "basin_hoist_t6": "unit_hoist",
          "cask_crane_t6": "unit_crane"}
CELLS = None
