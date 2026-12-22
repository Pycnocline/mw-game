"""Real shapes of furniture, trophy stands, catwalk parts and lamps (replacing full-cell placeholders).

Mirrors `mw_mod_blocks::SHAPED`: every key listed there has a `parts` shape here, and the Rust side
decides whether the block still blocks movement. Boxes are in 1/16 units, multiples of 0.5 (the world
stores 1/32), drawn facing north. Tiles come from `pack_fittings`, `pack_props` and `pack_masonry`.
Collision and selection come from the same boxes.
"""

WOOD, LEG, METAL, GLASS, GOLD = "planks", "workbench_leg", "bar_steel", "glass", "gold_bar"


def box(lo, hi, tex):
    return {"from": lo, "to": hi, "faces": {"all": tex}}


def entry(boxes, tex, render="cutout"):
    # The shells are factory placeholders and the `blocks` pack ships with the factory group.
    return {"feature": "factory", "model": "faces", "render": render, "faces": {"all": tex}, "parts": {"boxes": boxes}}


def table(tex):
    legs = [box([x, 0, z], [x + 2, 13, z + 2], LEG) for x in (1, 13) for z in (1, 13)]
    return entry([box([0, 13, 0], [16, 16, 16], tex)] + legs, tex)


def chair(tex):
    legs = [box([x, 0, z], [x + 2, 7, z + 2], LEG) for x in (3, 11) for z in (3, 11)]
    return entry(legs + [box([2, 7, 2], [14, 9, 14], tex), box([2, 9, 12], [14, 16, 14], tex)], tex)


def cabinet(tex):
    return entry([box([1, 0, 1], [15, 16, 15], tex), box([7, 7, 15], [9, 9, 16], GOLD)], tex)


def rack(tex):  # open frame with two shelves
    posts = [box([x, 0, z], [x + 2, 16, z + 2], LEG) for x in (0, 14) for z in (4, 10)]
    return entry(posts + [box([0, 3, 4], [16, 5, 12], tex), box([0, 9, 4], [16, 11, 12], tex)], tex)


def bell(tex):
    return entry([box([5, 0, 5], [11, 2, 11], tex), box([6.5, 2, 6.5], [9.5, 4, 9.5], METAL)], tex)


def wall_plate(tex):  # hangs on the north wall
    return entry([box([2, 3, 15], [14, 13, 16], tex)], tex)


def plinth(tex):
    return entry([box([2, 0, 2], [14, 3, 14], tex), box([4, 3, 4], [12, 11, 12], tex), box([2, 11, 2], [14, 13, 14], tex)], tex)


def deck(tex):  # floor grate, thin slab at the cell bottom
    return entry([box([0, 0, 0], [16, 2, 16], tex)], tex)


def deck_cable(tex):  # two cable runs only
    return entry([box([2, 0, 0], [5, 2, 16], tex), box([11, 0, 0], [14, 2, 16], tex)], tex)


def rail(tex):  # posts and a top rail along the north edge
    return entry([box([0, 0, 0], [2, 16, 2], tex), box([14, 0, 0], [16, 16, 2], tex), box([0, 14, 0], [16, 16, 2], tex),
                  box([0, 8, 0], [16, 9.5, 1.5], tex)], tex)


def stair(tex):  # two steps rising to the south
    return entry([box([0, 0, 0], [16, 8, 8], tex), box([0, 0, 8], [16, 16, 16], tex)], tex)


def floodlight(tex, glow):
    return entry([box([4, 0, 4], [12, 3, 12], METAL), box([3, 3, 3], [13, 11, 11], tex), box([4, 4, 11], [12, 10, 12.5], glow)], tex)


def ceiling_lamp(tex, glow):  # flat disc under the ceiling
    return entry([box([3, 13, 3], [13, 16, 13], METAL), box([4, 12, 4], [12, 13, 12], glow)], tex)


def lamp_post(tex, glow):  # one block tall, for the edge of a path
    return entry([box([4, 0, 4], [12, 2, 12], METAL), box([7, 2, 7], [9, 10, 9], tex), box([5, 14.5, 5], [11, 16, 11], METAL),
                  box([5.5, 10, 5.5], [10.5, 14.5, 10.5], glow)], tex)


def strip_light(tex, glow):  # a long tube under the ceiling
    return entry([box([0, 14.5, 6], [16, 16, 10], tex), box([1, 13, 7], [15, 14.5, 9], glow)], tex)


# key -> (builder, tiles); order mirrors `mw_mod_blocks::SHAPED`.
SHAPED = {
    "table": (table, "table_top"), "dining_table": (table, "table_top"), "feast_table": (table, "curtain_cloth"),
    "chair": (chair, "table_top"), "cabinet": (cabinet, "cabinet_front"),
    "tool_rack": (rack, WOOD), "display_rack": (rack, "dark_wood"), "desk_bell": (bell, GOLD),
    "picture_frame": (wall_plate, "painting"), "display_frame": (wall_plate, "empty_frame"), "map_frame": (wall_plate, "map_chart"),
    "trophy_plinth": (plinth, "marble"), "trophy_plaque": (wall_plate, "gold_plaque"),
    "catwalk": (deck, "grate_iron"), "catwalk_iron": (deck, "grate_iron"), "catwalk_steel": (deck, "grate_steel"),
    "catwalk_titanium": (deck, "grate_titanium"), "catwalk_wood": (deck, WOOD), "catwalk_glass": (deck, GLASS),
    "catwalk_cable": (deck_cable, "wire_strip"),
    "catwalk_rail_iron": (rail, "bar_iron"), "catwalk_rail_steel": (rail, "bar_steel"), "catwalk_rail_titanium": (rail, "bar_titanium"),
    "catwalk_stair_iron": (stair, "grate_iron"), "catwalk_stair_steel": (stair, "grate_steel"), "catwalk_stair_titanium": (stair, "grate_titanium"),
    "floodlight": (floodlight, "bar_steel", "lamp_white"), "ceiling_lamp": (ceiling_lamp, "bar_steel", "lamp_glow"),
    "lamp_post": (lamp_post, "bar_steel", "lamp_glow"), "strip_light": (strip_light, "bar_steel", "lamp_white"),
    "grow_lamp": (ceiling_lamp, "bar_steel", "lamp_grow"), "uv_lamp": (ceiling_lamp, "bar_steel", "lamp_white"),
}


def furniture_blocks():
    """Entries without the base: prefix."""
    out = {key: build(*tiles) for key, (build, *tiles) in SHAPED.items()}
    for key in ("table", "chair"):  # part of the survival base
        del out[key]["feature"]
    return out
