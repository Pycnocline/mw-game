"""Face art of the plant parts that stand apart from the plating: the unit hatches and the observation window."""
from pack_canvas import Canvas
from pack_palette import RAMPS

HULL, STEEL, TEAL = RAMPS["hull"], RAMPS["steel"], RAMPS["teal"]


# Component blocks of the large power plant units; mirrors `PlantPart` in mw-structure.
UNIT_PARTS = ("turbine_hp_casing", "turbine_lp_casing", "turbine_generator", "turbine_exciter", "pool_rod_drive",
              "pool_refueler", "basin_cooling_pump", "basin_hoist", "cask_crane")


def unit_part(c, name):
    """`c` is the plate the emblem goes on."""
    c.rect(3, 3, 13, 13, HULL[0])
    c.rect(4, 4, 12, 12, STEEL[1])
    bars = {"turbine_hp_casing": [(5, 5, 11, 11), (7, 3, 9, 13)],
            "turbine_lp_casing": [(5, 5, 6, 11), (7, 5, 9, 11), (10, 5, 11, 11)],
            "turbine_generator": [(5, 5, 11, 6), (5, 10, 11, 11), (7, 6, 9, 10)],
            "turbine_exciter": [(5, 5, 7, 7), (9, 5, 11, 7), (5, 9, 7, 11), (9, 9, 11, 11)],
            "pool_rod_drive": [(5, 4, 6, 12), (7, 6, 9, 12), (10, 4, 11, 12)],
            "pool_refueler": [(4, 5, 12, 6), (7, 6, 9, 11), (6, 11, 10, 12)],
            "basin_cooling_pump": [(6, 4, 10, 6), (4, 6, 6, 10), (10, 6, 12, 10), (6, 10, 10, 12), (7, 7, 9, 9)],
            "basin_hoist": [(4, 5, 12, 6), (5, 6, 6, 9), (10, 6, 11, 9), (6, 9, 10, 11)],
            "cask_crane": [(4, 4, 12, 6), (5, 6, 6, 12), (7, 8, 11, 11)]}[name]
    for x0, y0, x1, y1 in bars:
        c.rect(x0, y0, x1, y1, TEAL[4])
    return c


def window_tile(size):
    """An observation window: a plating frame around open glass with two glints, so the glow of the
    parts behind it shows through (the tile is cut out around the frame and glints)."""
    c = Canvas(size)
    c.rect(0, 0, 16, 16, HULL[0])
    c.rect(1, 1, 15, 15, HULL[2])
    c.rect(2, 2, 14, 14, (0, 0, 0, 0))
    c.rect(2, 2, 14, 3, HULL[1])
    c.rect(2, 2, 3, 14, HULL[1])
    for k in range(3):  # diagonal glints
        c.rect(5 + k, 10 - k, 7 + k, 11 - k, TEAL[4])
    c.rect(10, 5, 12, 6, TEAL[3])
    return c


def window_entry():
    """blocks.json entry of `base:shell_window`: one cut-out tile on every face."""
    return {"model": "faces", "faces": {"all": "plant_window"}, "render": "cutout"}
