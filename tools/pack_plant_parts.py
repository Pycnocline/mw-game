"""Placeholder looks for the parts of the large multi-block power plants.

A formed plant must read as one machine, so each role gets its own procedurally drawn tile set instead of
the shared machine shell art: dark plating for casings, a screen-and-lights panel for controllers, a copper
coil glowing blue for fusion ring segments, a hot lattice for fuel rods, and hatches for ports whose ring
colour tells item, fluid in, fluid out and energy apart. Final art is a handoff to the art owner; these
tiles only have to make the roles distinguishable. Output is deterministic.
"""
from pack_canvas import Canvas
from pack_machines import window
from pack_palette import RAMPS

HULL, STEEL, GLOW = RAMPS["hull"], RAMPS["steel"], RAMPS["glow"]
AMBER, TEAL, COPPER, VIOLET = RAMPS["amber"], RAMPS["teal"], RAMPS["copper"], RAMPS["violet"]
# Port kinds by ring colour.
PORT_RING = {"energy": AMBER, "fluid_in": TEAL, "fluid_out": COPPER, "item": VIOLET}

# `light` entries (level 0..15) of the emissive roles.
LIGHT = {"coil": {"level": 9, "color": "#58c8ff"}, "core": {"level": 8, "color": "#ff9a3c"},
         "controller": {"level": 3, "color": "#7ef0ff"}}


def _plate(size, trim=None):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, HULL[0])
    c.gradient(1, 1, 15, 15, STEEL[1], HULL[3])
    c.rect(1, 1, 15, 2, STEEL[3])
    c.rect(1, 1, 2, 15, STEEL[2])
    c.rect(1, 14, 15, 15, HULL[1])
    c.rect(14, 1, 15, 15, HULL[1])
    for x, y in ((3, 3), (12, 3), (3, 12), (12, 12)):  # rivets
        c.rect(x, y, x + 1, y + 1, STEEL[4])
    if trim:
        c.rect(2, 7, 14, 9, trim[1])
        c.rect(2, 7, 14, 8, trim[2])
    return c


def casing(size, kind):
    c = _plate(size, AMBER if kind == "side" else None)
    if kind == "top":
        c.rect(5, 5, 11, 11, HULL[1])
        c.rect(6, 6, 10, 10, STEEL[2])
    return c


def controller(size, kind):
    c = _plate(size)
    if kind == "front":
        window(c, 3, 3, 13, 9)
        c.rect(4, 4, 12, 8, GLOW[0])
        for i, h in enumerate((2, 3, 1, 3, 2, 3, 1, 2)):  # a status graph on the screen
            c.rect(4 + i, 8 - h, 5 + i, 8, GLOW[3])
        for k in range(4):
            c.rect(4 + 2 * k, 11, 5 + 2 * k, 12, (GLOW if k % 2 == 0 else AMBER)[4])
        c.rect(11, 11, 12, 12, RAMPS["tubegreen"][3])
        c.bloom()
    elif kind == "top":
        c.rect(5, 5, 11, 11, HULL[1])
        c.rect(7, 7, 9, 9, GLOW[3])
        c.bloom()
    return c


def coil(size, kind):
    """Copper windings over a glowing blue conduit; the same on every face so a ring reads from any side."""
    c = Canvas(size)
    c.rect(0, 0, 16, 16, HULL[0])
    c.rect(1, 1, 15, 15, GLOW[0])
    c.rect(1, 6, 15, 10, GLOW[3])
    c.rect(1, 7, 15, 9, GLOW[4])
    for x in range(2, 15, 3):  # windings
        c.rect(x, 1, x + 2, 15, COPPER[2])
        c.rect(x, 1, x + 1, 15, COPPER[4])
        c.rect(x + 1, 1, x + 2, 15, COPPER[0])
    c.rect(0, 0, 16, 1, HULL[0])
    c.rect(0, 15, 16, 16, HULL[0])
    c.bloom(0.8)
    return c


def core(size, kind):
    """A hot rod lattice for fuel rods."""
    c = Canvas(size)
    c.rect(0, 0, 16, 16, HULL[0])
    c.rect(1, 1, 15, 15, HULL[2])
    for x in (3, 7, 11):
        c.rect(x, 1, x + 2, 15, AMBER[2])
        c.rect(x, 1, x + 1, 15, AMBER[4])
    c.rect(1, 7, 15, 9, HULL[1])
    c.bloom(0.7)
    return c


def port(size, kind, ring):
    c = _plate(size)
    if kind == "front" or kind == "side":
        c.rect(4, 4, 12, 12, ring[1])
        c.rect(5, 5, 11, 11, ring[3])
        c.rect(6, 6, 10, 10, HULL[0])
        c.rect(7, 7, 9, 9, ring[4])
        c.bloom(0.4)
    else:
        c.rect(6, 6, 10, 10, ring[2])
    return c


def plant_part_tiles(size=16):
    """Texture name -> image for every plant part set (`plant_<role>_front|side|top`)."""
    out = {}
    for k in ("front", "side", "top"):
        out[f"plant_casing_{k}"] = casing(size, k).image()
        out[f"plant_controller_{k}"] = controller(size, k).image()
        out[f"plant_coil_{k}"] = coil(size, k).image()
        out[f"plant_core_{k}"] = core(size, k).image()
        for kind, ring in PORT_RING.items():
            out[f"plant_port_{kind}_{k}"] = port(size, k, ring).image()
    return out


CONTROLLER_PREFIXES = ("fusion_ring_controller", "fission_core_controller", "enriched_reactor_controller",
                       "turbine_controller", "incinerator_large_controller", "plasma_turbine_controller",
                       "smelter_controller")
CASING_PREFIXES = ("shell_t", "fission_core_casing", "enriched_reactor_casing", "incinerator_large_liner")


def plant_look(key):
    """Role set name (`plant_casing`, `plant_port_fluid_in`, ...) of a block key, or None to keep the shell look."""
    if key.startswith(CONTROLLER_PREFIXES):
        return "plant_controller"
    if key.startswith(CASING_PREFIXES):
        return "plant_casing"
    if key.startswith("fusion_ring_segment"):
        return "plant_coil"
    if key == "fission_fuel_rod":
        return "plant_core"
    if key.startswith("port_energy"):
        return "plant_port_energy"
    if key.startswith("port_item"):
        return "plant_port_item"
    if key.startswith(("port_fluid_out", "turbine_condensate_outlet", "reactor_waste_port", "fusion_plasma_port")):
        return "plant_port_fluid_out"
    if key.startswith(("port_fluid_in", "turbine_steam_inlet", "reactor_coolant_port", "reactor_booster_port",
                       "fusion_fuel_port", "steam_valve")):
        return "plant_port_fluid_in"
    return None


def plant_entry(look):
    entry = {"model": "faces", "faces": {"front": look + "_front", "side": look + "_side",
                                         "up": look + "_top", "down": look + "_top"}}
    role = look.removeprefix("plant_")
    if role in LIGHT:
        entry["light"] = dict(LIGHT[role])
    return entry
