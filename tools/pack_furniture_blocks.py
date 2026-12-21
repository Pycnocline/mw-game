"""Real shapes of furniture, trophy stands, catwalk parts and lamps (replacing full-cell placeholders).

Mirrors `mw_mod_blocks::SHAPED`: every key listed there has a `parts` shape here, and the Rust side
decides whether the block still blocks movement. Boxes are in 1/16 units, multiples of 0.5 (the world
stores 1/32), drawn facing north. Wooden pieces use the plank tile, metal pieces the plate tile and the
catwalk glass the glass tile; final art is the art owner's. Collision and selection come from the same boxes.
"""

WOOD, METAL, GLASS = "planks", "plate", "glass"


def box(lo, hi, tex):
    return {"from": lo, "to": hi, "faces": {"all": tex}}


def entry(boxes, tex, render="cutout"):
    # The shells are factory placeholders and the `blocks` pack ships with the factory group.
    return {"feature": "factory", "model": "faces", "render": render, "faces": {"all": tex}, "parts": {"boxes": boxes}}


def table(tex):
    legs = [box([x, 0, z], [x + 2, 13, z + 2], tex) for x in (1, 13) for z in (1, 13)]
    return entry([box([0, 13, 0], [16, 16, 16], tex)] + legs, tex)


def chair(tex):
    legs = [box([x, 0, z], [x + 2, 7, z + 2], tex) for x in (3, 11) for z in (3, 11)]
    return entry(legs + [box([2, 7, 2], [14, 9, 14], tex), box([2, 9, 12], [14, 16, 14], tex)], tex)


def cabinet(tex):
    return entry([box([1, 0, 1], [15, 16, 15], tex), box([7, 7, 15], [9, 9, 16], METAL)], tex)


def rack(tex):  # open frame with two shelves
    posts = [box([x, 0, z], [x + 2, 16, z + 2], tex) for x in (0, 14) for z in (4, 10)]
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


def floodlight(tex):
    return entry([box([4, 0, 4], [12, 3, 12], METAL), box([3, 3, 3], [13, 11, 11], tex), box([4, 4, 11], [12, 10, 12.5], GLASS)], tex)


def ceiling_lamp(tex):  # flat disc under the ceiling
    return entry([box([3, 13, 3], [13, 16, 13], METAL), box([4, 12, 4], [12, 13, 12], GLASS)], tex)


# key -> (builder, tile); order mirrors `mw_mod_blocks::SHAPED`.
SHAPED = {
    "table": (table, WOOD), "dining_table": (table, WOOD), "feast_table": (table, WOOD),
    "chair": (chair, WOOD), "cabinet": (cabinet, WOOD),
    "tool_rack": (rack, WOOD), "display_rack": (rack, WOOD), "desk_bell": (bell, METAL),
    "picture_frame": (wall_plate, WOOD), "item_frame": (wall_plate, WOOD), "map_frame": (wall_plate, WOOD),
    "trophy_plinth": (plinth, METAL), "trophy_plaque": (wall_plate, METAL),
    "catwalk": (deck, METAL), "catwalk_iron": (deck, METAL), "catwalk_steel": (deck, METAL),
    "catwalk_titanium": (deck, METAL), "catwalk_wood": (deck, WOOD), "catwalk_glass": (deck, GLASS),
    "catwalk_cable": (deck_cable, METAL),
    "catwalk_rail_iron": (rail, METAL), "catwalk_rail_steel": (rail, METAL), "catwalk_rail_titanium": (rail, METAL),
    "catwalk_stair_iron": (stair, METAL), "catwalk_stair_steel": (stair, METAL), "catwalk_stair_titanium": (stair, METAL),
    "floodlight": (floodlight, METAL), "ceiling_lamp": (ceiling_lamp, METAL),
    "grow_lamp": (ceiling_lamp, METAL), "uv_lamp": (ceiling_lamp, METAL),
}


def furniture_blocks():
    """Entries without the base: prefix."""
    return {key: build(tex) for key, (build, tex) in SHAPED.items()}
