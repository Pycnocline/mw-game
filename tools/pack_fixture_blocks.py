"""Box models of fences, lamps, storage fronts and small furniture from the content shards.

These blocks used to show a full machine shell. Boxes are in 1/16 units, multiples of
0.5, drawn facing north. Tiles come from `pack_fittings`, `pack_props` and `pack_chests`."""

RAIL, LEG, BAR, STEEL = "ladder_rail", "workbench_leg", "iron_bar", "bar_steel"


def box(x0, y0, z0, x1, y1, z1, tex):
    return {"from": [x0, y0, z0], "to": [x1, y1, z1], "faces": {"all": tex} if isinstance(tex, str) else tex}


def entry(tex, *boxes, **parts):
    return {"feature": "factory", "model": "faces", "render": "cutout", "faces": {"all": tex},
            "parts": {**({"boxes": list(boxes)} if boxes else {}), **parts}}


def _base(block):
    """A block of the survival base: drawn with or without the factory."""
    return {k: v for k, v in block.items() if k != "feature"}


def cube(front, side, top=None):
    """A full block as one box: only a box can show its front on the north side like every other model."""
    return entry(side, box(0, 0, 0, 16, 16, 16, {"all": side, "up": top or side, "front": front}))


def fence(post, rail, cap):
    """A post that grows rails toward neighbors; `fence` keeps the rails level and solid."""
    return entry(post, fence=True, core=[box(6, 0, 6, 10, 15, 10, post), box(5.5, 15, 5.5, 10.5, 16, 10.5, cap)],
                 arm=[box(10, 5, 7, 16, 8, 9, rail), box(10, 11, 7, 16, 14, 9, rail)])


def corners(x0, x1, z0, z1, width, y0, y1, tex):
    return [box(x, y0, z, x + width, y1, z + width, tex) for x in (x0, x1 - width) for z in (z0, z1 - width)]


def ladder(tex):
    rails = [box(x, 0, 14, x + 1.5, 16, 15.5, tex) for x in (2, 12.5)]
    return entry(tex, *rails, *[box(3.5, y, 14, 12.5, y + 1, 15, tex) for y in (1.5, 5.5, 9.5, 13.5)])


def scaffold():
    posts = corners(0, 16, 0, 16, 2, 0, 14, RAIL)
    ties = [box(2, 6, z, 14, 7.5, z + 1, RAIL) for z in (0.5, 14.5)] + [box(x, 6, 2, x + 1, 7.5, 14, RAIL) for x in (0.5, 14.5)]
    return entry(RAIL, box(0, 14, 0, 16, 16, 16, "planks"), *posts, *ties)


def trellis():
    lattice = [box(x, 0, 7, x + 1.5, 16, 8, RAIL) for x in (1, 5, 9.5, 13.5)]
    return entry(RAIL, *lattice, *[box(0, y, 8, 16, y + 1.5, 9, RAIL) for y in (2, 7, 12)])


def barricade():
    return entry(RAIL, *corners(1, 15, 5, 11, 2, 0, 14, LEG), box(0, 3, 4, 16, 7, 5, "planks"), box(0, 9, 4, 16, 13, 5, "planks"))


def stand(body, head):
    """A figure on a pole: scarecrow, dummy and armor stand."""
    return entry(body, box(3, 0, 3, 13, 1, 13, LEG), box(7, 1, 7, 9, 6, 9, LEG), box(5, 5, 6, 11, 11, 10, body),
                 box(1, 8.5, 7, 15, 10.5, 9, body if head != body else LEG), box(5.5, 11, 5.5, 10.5, 16, 10.5, head))


def housed(glow, *boxes):
    """A lamp: metal boxes given as tuples, plus one glowing box last."""
    metal, light = boxes[:-1], boxes[-1]
    return entry("plate", *[box(*b, STEEL) for b in metal], box(*light, glow))


def flame(*corners):
    return {**box(*corners, "torch_flame"), "flame": True}


def chandelier():
    arms = [box(2, 6, 7, 14, 7, 9, "gold_bar"), box(7, 6, 2, 9, 7, 14, "gold_bar")]
    spots = ((2, 7), (12, 7), (7, 2), (7, 12))
    return entry("gold_bar", box(7.5, 7, 7.5, 8.5, 16, 8.5, "gold_bar"), box(6, 4, 6, 10, 7, 10, "gold_bar"), *arms,
                 *[box(x, 7, z, x + 2, 10, z + 2, "wax") for x, z in spots],
                 *[flame(x + 0.5, 10, z + 0.5, x + 1.5, 11.5, z + 1.5) for x, z in spots])


def candle(y):
    return entry("wax", box(6.5, y, 6.5, 9.5, y + 7, 9.5, "wax"), flame(7.5, y + 7, 7.5, 8.5, y + 9.5, 8.5))


def pot():
    return entry("terracotta", box(5, 0, 5, 11, 5, 11, "terracotta"), box(4.5, 5, 4.5, 11.5, 7, 11.5, {"all": "terracotta", "up": "farmland_rich_top"}))


def planter():
    wall = [box(0, 0, z, 16, 8, z + 1.5, "planks") for z in (2, 12.5)] + [box(x, 0, 3.5, x + 1.5, 8, 12.5, "planks") for x in (0, 14.5)]
    return entry("planks", *wall, box(1.5, 0, 3.5, 14.5, 7, 12.5, {"all": "planks", "up": "farmland_rich_top"}))


def board(face):
    """A sign board on two legs."""
    return entry(face, box(0, 3, 7, 16, 16, 9, {"all": "dark_wood", "north": face, "south": face}),
                 box(1, 0, 7, 3, 3, 9, LEG), box(13, 0, 7, 15, 3, 9, LEG))


def mailbox():
    return entry("planks", box(7, 0, 7, 9, 8, 9, LEG), box(4, 8, 2, 12, 14, 14, "bar_iron"), box(5, 14, 3, 11, 15, 13, "bar_iron"),
                 box(12, 10, 9, 13, 15, 10, "gold_bar"), box(5.5, 11.5, 1.5, 10.5, 12.5, 2, "soot"))


def composter():
    ring = [box(0, 0, z, 16, 15, z + 2, "planks") for z in (0, 14)] + [box(x, 0, 2, x + 2, 15, 14, "planks") for x in (0, 14)]
    return entry("planks", *ring, box(2, 0, 2, 14, 11, 14, {"all": "planks", "up": "soil_humus"}))


def spikes():
    tips = [(3, 3), (11, 3), (7, 7), (3, 11), (11, 11)]
    return entry(LEG, box(0, 0, 0, 16, 1, 16, "planks"), *[box(x, 1, z, x + 2, 7, z + 2, LEG) for x, z in tips],
                 *[box(x + 0.5, 7, z + 0.5, x + 1.5, 10, z + 1.5, RAIL) for x, z in tips])


def counter(top):
    return entry("cabinet_front", box(0, 1.5, 1, 16, 14, 16, {"all": "cabinet_front", "up": top}), box(1, 0, 2, 15, 1.5, 15, "soot"),
                 box(0, 14, 0, 16, 16, 16, {"all": "table_top", "up": top}))


def drying_rack():
    return entry(RAIL, *corners(1, 15, 3, 13, 2, 0, 15, LEG), box(0, 15, 3, 16, 16, 5, RAIL), box(0, 15, 11, 16, 16, 13, RAIL),
                 *[box(x, 14, 3, x + 1, 15, 13, RAIL) for x in (3, 7.5, 12)])


def deck(*runs):
    return entry("planks", *[box(*r, "planks") for r in runs])


def rail(metal):
    """Flat track: a sleeper in the middle, then rails and sleepers toward each neighboring rail."""
    return _base(entry(metal, core=[box(3, 0, 3, 13, 1, 13, RAIL), box(5, 1, 5, 11, 2, 11, metal)],
                       arm=[box(13, 0, 3, 16, 1, 13, RAIL), box(8, 1, 5, 16, 2, 6, metal), box(8, 1, 10, 16, 2, 11, metal)]))


def fixture_blocks():
    """Entries without the base: prefix."""
    b = {
        "rail": rail("bar_iron"), "rail_booster": rail("carpet_orange"),
        "fence_wood": _base(fence("ladder_rail", "ladder_rail", "dark_wood")), "fence_steel": fence("bar_steel", "bar_steel", "bar_iron"),
        "scaffold": scaffold(), "trellis": trellis(), "barricade": barricade(),
        "boardwalk_plank": deck((0, 14, 0, 16, 16, 5), (0, 14, 5.5, 16, 16, 10.5), (0, 14, 11, 16, 16, 16)),
        "rope_bridge": entry("planks", *[box(1, 1, z, 15, 2, z + 3, "planks") for z in (0.5, 4.5, 8.5, 12.5)],
                             box(0.5, 0, 0, 1.5, 1, 16, "rope"), box(14.5, 0, 0, 15.5, 1, 16, "rope")),
        "scarecrow": stand("burlap", "hay_bale_side"), "training_dummy": stand("burlap", "target"), "armor_stand": stand("dark_wood", "dark_wood"),
        "candle": candle(0), "deco_float_candle": candle(5), "deco_chandelier": chandelier(),
        "fluorescent_tube": housed("lamp_white", (1, 14.5, 6, 15, 16, 10), (0.5, 12.5, 6.5, 2, 14.5, 9.5), (14, 12.5, 6.5, 15.5, 14.5, 9.5), (2, 12.5, 7, 14, 14, 9)),
        "fluorescent_panel": housed("lamp_white", (0, 15, 0, 16, 16, 16), (1, 14, 1, 15, 15, 15)),
        "status_lamp": housed("lamp_green", (5, 0, 5, 11, 2, 11), (6, 2, 6, 10, 7, 10)),
        "alarm_lamp": housed("lamp_off", (4, 0, 4, 12, 3, 12), (5.5, 9, 5.5, 10.5, 10, 10.5), (5, 3, 5, 11, 9, 11)),
        "alarm_lamp_ready": housed("lamp_glow", (4, 0, 4, 12, 3, 12), (5.5, 9, 5.5, 10.5, 10, 10.5), (5, 3, 5, 11, 9, 11)),
        "alarm_lamp_lit": housed("lamp_red", (4, 0, 4, 12, 3, 12), (5.5, 9, 5.5, 10.5, 10, 10.5), (5, 3, 5, 11, 9, 11)),
        "flower_pot": pot(), "planter_box": planter(), "notice_board": board("notice_board"), "warning_sign": board("warning_sign"),
        "mailbox": mailbox(), "composter": composter(), "spike_stake": spikes(),
        "kitchen_counter": counter("table_top"), "sink": counter("sink_top"), "drying_rack": drying_rack(),
        "door_airlock": cube("door_airlock", "metal_block"), "door_lock": cube("door_lock", "metal_block"),
        "safe": cube("safe_front", "metal_block"), "target_block": cube("target", "target"),
    }
    for metal in ("iron", "steel", "titanium"):
        b["catwalk_ladder_" + metal] = ladder("bar_" + metal)
    for n in (1, 2, 4):
        b[f"drawer_{n}"] = cube(f"drawer_front_{n}", "bench_board")
    return b


def bed_blocks():
    """The two-cell bed, drawn facing north: the foot keeps the placed cell, the head lies at +z.

    Posts and rails of timber, a teal quilt over a linen mattress (top at 9/16) and a bolster."""
    posts = lambda z0, z1, top: [b for x in (0, 13.5) for b in (
        box(x, 0, z0, x + 2.5, top, z1, LEG), box(x + 0.5, top, z0 + 0.5, x + 2, top + 1, z1 - 0.5, "planks"))]
    rails = lambda z0, z1: [box(x, 3, z0, x + 1.5, 6, z1, "planks") for x in (0.5, 14)]
    foot = [*posts(0, 2.5, 8), box(2.5, 3, 0.5, 13.5, 8, 2, "planks"), *rails(2.5, 16),
            box(2, 4, 2, 14, 7, 16, "linen"), box(1.5, 6, 2, 14.5, 9, 16, "blanket")]
    head = [*posts(13.5, 16, 14), box(2.5, 4, 14, 13.5, 12, 15.5, "planks"),
            box(5, 12, 14, 11, 13.5, 15.5, "planks"), *rails(0, 13.5),
            box(2, 4, 0, 14, 9, 14, "linen"), box(1.5, 6, 0, 14.5, 9, 5, "blanket"),
            box(3, 9, 9, 13, 11, 13, "linen")]
    out = {}
    for name, boxes in (("bed", foot), ("bed_head", head)):
        for turn, facing in enumerate(("", ":east", ":south", ":west")):
            turned = {"rotate_y": turn} if turn else {}
            # Only textures named in `faces` soak up rain; the bolster is cloth too.
            faces = {"all": "blanket", "down": "linen"}
            out[name + facing] = entry("blanket", *boxes, **turned) | {"faces": faces, "soaks": "cloth"}
    return out


def enchant_blocks():
    """Tables and basins of the inscription system."""
    def cube(side, top, bottom=None):
        return {"model": "faces", "faces": {"up": top, "side": side, "down": bottom or side}}
    return {
        "inscription_table": cube("planks", "tech_stone_table_rune_a_violet_t2"),
        "disenchant_basin": cube("deco_stone_brick", "tech_timber_table_level_down_teal"),
        "fusion_forge": cube("iron_block", "tech_timber_table_merge_gold"),
        "archive_shelf": {"model": "faces", "faces": {"all": "tech_timber_table_book_glow"}},
    }


def home_blocks():
    """The two-high wooden door and the two-cell bed; the survival base registers these itself."""
    b = {}
    for half in ("lower", "upper"):
        leaf = "door_oak_" + half
        for state, hi in (("closed", (16, 16, 3)), ("open", (3, 16, 16))):
            b[f"wooden_door_{half}_{state}"] = entry(leaf, box(0, 0, 0, *hi, {"all": leaf, "up": "ladder_rail", "down": "ladder_rail"}))
    b.update(bed_blocks())
    for block in b.values():
        del block["feature"]
    b.update(enchant_blocks())
    return b
