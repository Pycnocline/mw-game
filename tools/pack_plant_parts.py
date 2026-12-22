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
CRIT = RAMPS["crystal"][3]
# Port kinds by ring colour.
PORT_RING = {"energy": AMBER, "fluid_in": TEAL, "fluid_out": COPPER, "item": VIOLET}

# `light` entries (level 0..15) of the emissive roles.
LIGHT = {"lattice": {"level": 14, "color": "#58c8ff"}, "coil": {"level": 9, "color": "#58c8ff"}, "core": {"level": 8, "color": "#ff9a3c"},
         "controller": {"level": 4, "color": "#7ef0ff"}, "screen": {"level": 5, "color": "#7ef0ff"}}
# Standby (formed, idle) variants glow faintly; the running ones use the full level above.
READY_LIGHT = {"lattice": {"level": 2, "color": "#58c8ff"}, "coil": {"level": 2, "color": "#58c8ff"}, "controller": {"level": 2, "color": "#7ef0ff"},
               "core": {"level": 2, "color": "#ff9a3c"}, "screen": {"level": 4, "color": "#ffb84a"}}
# Blocks with `_ready` / `_lit` twins; mirrors `mw_content::shard_blocks::GLOW_PARTS`.
GLOW_PARTS = ("incinerator_large_controller_t3", "turbine_controller_t3", "enriched_reactor_controller_t4",
              "plasma_turbine_controller_t5", "fission_core_controller_t3", "fusion_ring_controller_t5",
              "fusion_ring_controller_t6", "fusion_ring_controller_t7", "fusion_ring_segment_t5",
              "fusion_ring_segment_t6", "fusion_ring_segment_t7", "pool_core_controller_t6", "pool_core_grid_t6",
              "grand_turbine_controller_t6", "fuel_basin_controller_t6", "dry_store_controller_t6", "kiln_ctrl", "smelter_chamber",
              *(f"smelter_controller_t{t}" for t in range(1, 8)),
              "alarm_lamp", "alarm_horn", "info_screen")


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


def controller(size, kind, state="off"):
    """Front panel: dark and one red light when unformed, a dim idle line and amber light when formed,
    a live graph and cyan lights when running."""
    c = _plate(size)
    if kind == "front":
        window(c, 3, 3, 13, 9)
        c.rect(4, 4, 12, 8, GLOW[0] if state != "off" else HULL[0])
        if state == "ready":
            c.rect(4, 7, 12, 8, RAMPS["tubegreen"][1])
        elif state == "lit":
            for i, h in enumerate((2, 3, 1, 3, 2, 3, 1, 2)):  # a status graph on the screen
                c.rect(4 + i, 8 - h, 5 + i, 8, GLOW[3])
        lights = {"off": (HULL[2],) * 4, "ready": (AMBER[3],) * 2 + (HULL[2],) * 2,
                  "lit": tuple((GLOW if k % 2 == 0 else AMBER)[4] for k in range(4))}[state]
        for k, col in enumerate(lights):
            c.rect(4 + 2 * k, 11, 5 + 2 * k, 12, col)
        c.rect(11, 11, 12, 12, {"off": CRIT, "ready": AMBER[3], "lit": RAMPS["tubegreen"][3]}[state])
        if state != "off":
            c.bloom()
    elif kind == "top":
        c.rect(5, 5, 11, 11, HULL[1])
        c.rect(7, 7, 9, 9, GLOW[3] if state == "lit" else HULL[2])
        if state == "lit":
            c.bloom()
    return c


def screen(size, kind, state="off"):
    """A wall screen filling the whole face, so a wall of them reads as one display. Dark when it shows
    nothing, an amber warning sign when its machine stands still, a live graph when it runs."""
    c = Canvas(size)
    c.rect(0, 0, 16, 16, HULL[0])
    if kind == "top":
        c.rect(1, 1, 15, 15, HULL[2])
        return c
    c.rect(1, 1, 15, 15, GLOW[0] if state == "lit" else HULL[1])
    if state == "off":
        c.rect(3, 12, 7, 13, HULL[2])
        return c
    if state == "ready":
        for k in range(5):  # warning triangle
            c.rect(7 - k, 3 + 2 * k, 9 + k, 5 + 2 * k, AMBER[3])
        c.rect(7, 6, 9, 10, HULL[0])
        c.rect(7, 11, 9, 12, HULL[0])
    else:
        for y in (5, 9):  # grid lines behind the curve
            c.rect(2, y, 14, y + 1, GLOW[1])
        for i, h in enumerate((3, 4, 6, 5, 7, 8, 6, 7, 8, 7, 8, 8)):
            c.rect(2 + i, 11 - h, 3 + i, 12 - h, GLOW[4])
        for k, n in enumerate((4, 3, 4)):  # readings under the graph
            c.rect(2 + 4 * k, 13, 2 + 4 * k + n - 1, 14, RAMPS["tubegreen"][3] if k == 0 else GLOW[3])
    c.bloom(0.5)
    return c


def coil(size, kind, state="off"):
    """Copper windings over a conduit; the same on every face so a ring reads from any side.
    Dark when the ring is not running, faintly lit when formed, glowing blue when running."""
    c = Canvas(size)
    c.rect(0, 0, 16, 16, HULL[0])
    c.rect(1, 1, 15, 15, GLOW[0])
    glow = {"off": (HULL[2], HULL[3]), "ready": (GLOW[1], GLOW[2]), "lit": (GLOW[3], GLOW[4])}[state]
    c.rect(1, 6, 15, 10, glow[0])
    c.rect(1, 7, 15, 9, glow[1])
    for x in range(2, 15, 3):  # windings
        c.rect(x, 1, x + 2, 15, COPPER[2])
        c.rect(x, 1, x + 1, 15, COPPER[4] if state != "off" else COPPER[3])
        c.rect(x + 1, 1, x + 2, 15, COPPER[0])
    c.rect(0, 0, 16, 1, HULL[0])
    c.rect(0, 15, 16, 16, HULL[0])
    if state == "lit":
        c.bloom(0.8)
    return c


def core(size, kind, state="off"):
    """A rod lattice for fuel rods and furnace chambers: dark when cold, a faint ember when formed, white-hot when running."""
    c = Canvas(size)
    c.rect(0, 0, 16, 16, HULL[0])
    c.rect(1, 1, 15, 15, HULL[2])
    rod = {"off": (AMBER[2], AMBER[4]), "ready": (AMBER[1], AMBER[2]), "lit": (AMBER[3], AMBER[4])}[state]
    for x in (3, 7, 11):
        c.rect(x, 1, x + 2, 15, rod[0])
        c.rect(x, 1, x + 1, 15, rod[1])
    c.rect(1, 7, 15, 9, HULL[1])
    if state != "ready":
        c.bloom(0.7)
    return c


def lattice(size, kind, state="off"):
    """The fuel grid of the pool reactor: steel spacers around slim rods, grey when cold. A running grid
    glows blue between the rods, so the whole pool lights up from below."""
    c = Canvas(size)
    lit = state == "lit"
    gap = {"off": GLOW[0], "ready": GLOW[1], "lit": GLOW[3]}[state]
    c.rect(0, 0, 16, 16, HULL[1])
    c.rect(1, 1, 15, 15, gap)
    if kind == "top":  # rod ends seen from above
        for x in range(2, 14, 3):
            for y in range(2, 14, 3):
                c.rect(x, y, x + 2, y + 2, GLOW[4] if lit else STEEL[2])
                c.rect(x + 1, y + 1, x + 2, y + 2, GLOW[3] if lit else STEEL[1])
    else:
        for x in range(2, 14, 3):
            c.rect(x, 1, x + 2, 15, STEEL[2])
            c.rect(x, 1, x + 1, 15, GLOW[4] if lit else STEEL[3])
        for y in (4, 11):  # spacer bands
            c.rect(1, y, 15, y + 1, STEEL[3])
            c.rect(1, y + 1, 15, y + 2, HULL[1])
    if lit:
        c.bloom(0.8)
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


def plant_part_tiles(size=16):
    """Texture name -> image for every plant part set (`plant_<role>_front|side|top`)."""
    out = {"plant_window": window_tile(size).image()}
    for k in ("front", "side", "top"):
        out[f"plant_casing_{k}"] = casing(size, k).image()
        out[f"plant_controller_{k}"] = controller(size, k).image()
        out[f"plant_coil_{k}"] = coil(size, k).image()
        out[f"plant_screen_{k}"] = screen(size, k).image()
        for state in ("ready", "lit"):
            out[f"plant_controller_{state}_{k}"] = controller(size, k, state).image()
            out[f"plant_lattice_{state}_{k}"] = lattice(size, k, state).image()
            out[f"plant_coil_{state}_{k}"] = coil(size, k, state).image()
            out[f"plant_screen_{state}_{k}"] = screen(size, k, state).image()
        out[f"plant_lattice_{k}"] = lattice(size, k).image()
        out[f"plant_core_{k}"] = core(size, k).image()
        for state in ("ready", "lit"):
            out[f"plant_core_{state}_{k}"] = core(size, k, state).image()
        for kind, ring in PORT_RING.items():
            out[f"plant_port_{kind}_{k}"] = port(size, k, ring).image()
    return out


CONTROLLER_PREFIXES = ("fusion_ring_controller", "fission_core_controller", "enriched_reactor_controller",
                       "turbine_controller", "incinerator_large_controller", "plasma_turbine_controller",
                       "smelter_controller", "pool_core_controller", "grand_turbine_controller", "fuel_basin_controller",
                       "dry_store_controller")
CASING_PREFIXES = ("shell_t", "fission_core_casing", "enriched_reactor_casing", "incinerator_large_liner")


def plant_look(key):
    """Role set name (`plant_casing`, `plant_port_fluid_in`, ...) of a block key, or None to keep the shell look."""
    if key.startswith(CONTROLLER_PREFIXES):
        return "plant_controller"
    if key.startswith(CASING_PREFIXES):
        return "plant_casing"
    if key == "info_screen":
        return "plant_screen"
    if key.startswith("fusion_ring_segment"):
        return "plant_coil"
    if key.startswith("pool_core_grid"):
        return "plant_lattice"
    if key in ("fission_fuel_rod", "smelter_chamber"):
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


def plant_entry(look, state=None):
    """blocks.json entry of a role look; `state` is None for the base block, `ready` or `lit` for its twins."""
    name = look if state is None else f"{look}_{state}"
    entry = {"model": "faces", "faces": {"front": name + "_front", "side": name + "_side",
                                         "up": name + "_top", "down": name + "_top"}}
    role = look.removeprefix("plant_")
    light = {None: {"core": LIGHT["core"]}, "ready": READY_LIGHT, "lit": LIGHT}[state].get(role)
    if light:
        entry["light"] = dict(light)
    return entry


# Alarms keep the generator casing; only the lit twin swaps to the lit controller plates.
ALARM_LIGHTS = {"alarm_lamp": "#ff5a4a", "alarm_horn": "#ffb84a"}


def alarm_entry(key, state):
    base = "plant_controller_lit" if state == "lit" else "generator"
    front, side, top = (f"{base}_{face}" for face in ("front", "side", "top"))
    return {"faces": {"down": top, "front": front, "side": side, "up": top},
            "light": {"color": ALARM_LIGHTS[key], "level": 9 if state == "lit" else 2},
            "model": "faces"}


def plant_twins():
    """blocks.json entries of the `_ready` and `_lit` twins of the glow parts. The kiln controller keeps
    its furnace look (its twins are patched in `blocks.json` with the same faces and a dimmer or brighter light)."""
    out = {}
    for key in GLOW_PARTS:
        if key == "kiln_ctrl":
            continue
        if key in ALARM_LIGHTS:
            out[f"{key}_ready"] = alarm_entry(key, "ready")
            out[f"{key}_lit"] = alarm_entry(key, "lit")
            continue
        look = plant_look(key)
        for state in ("ready", "lit"):
            out[f"{key}_{state}"] = plant_entry(look, state)
    return out
