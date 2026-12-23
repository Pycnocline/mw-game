"""16x16 icons indexed by item keys from content packs. Block items are small
isometric cubes composed from the block's own tiles; materials and tools are
drawn from the ramps."""
from pack_buckets import bucket_icons
from pack_casting import bell_icon
from pack_fishing import fishing_icons
from pack_fluid_fields import survey_icons
from pack_glass import glass_icons
from pack_hand_tools import axe, shears, shovel
from pack_icons_survival import survival_icons
from pack_icons_tier1 import tier1_icons
from pack_iso import iso_cube
from pack_iso_parts import iso_parts
from pack_solar import solar_icons
from pack_lantern import lantern_blocks
from pack_villager import invite_icon
from pack_palette import RAMPS, TILE, new_tile

def lump(ramp_name, specks=None):
    c = RAMPS[ramp_name]
    img = new_tile()
    for y in range(4, 13):
        for x in range(3, 13):
            if (x - 7.5) ** 2 / 20 + (y - 8.5) ** 2 / 16 < 1:
                img.putpixel((x, y), c[4] if y < 7 else c[2] if y < 10 else c[0])
    for p in specks or ():
        img.putpixel(p, RAMPS["steel"][4])
    return img


def ore_lump(metal):
    img = lump("slate")
    for p in ((6, 7), (9, 6), (8, 10), (5, 9), (10, 9)):
        img.putpixel(p, RAMPS[metal][3])
        img.putpixel((p[0] + 1, p[1]), RAMPS[metal][2])
    return img


def ingot(metal):
    c = RAMPS[metal]
    img = new_tile()
    for y in range(6, 12):
        for x in range(2 + (11 - y) // 2, 14 - (y - 6) // 2):
            img.putpixel((x, y), c[4] if y == 6 else c[3] if y < 9 else c[2])
    for x in range(3, 13):
        img.putpixel((x, 12), c[0])
    return img


def gear():
    c = RAMPS["steel"]
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            d = ((x - 7.5) ** 2 + (y - 7.5) ** 2) ** 0.5
            if 2.2 <= d <= 5.5 or ((x + y) % 4 < 2 and 5.5 <= d <= 7.3):
                img.putpixel((x, y), c[3] if y < 8 else c[1])
    return img


def stick():
    img = new_tile()
    for i in range(3, 13):
        img.putpixel((i, 15 - i), RAMPS["wood"][3])
        img.putpixel((i + 1, 15 - i), RAMPS["bark"][2])
    return img


def wire():
    img, c = new_tile(), RAMPS["copper"]
    for y in range(4, 12):
        for x in range(4, 12):
            if (x - 7.5) ** 2 + (y - 7.5) ** 2 <= 16 and (x - 7.5) ** 2 + (y - 7.5) ** 2 >= 4:
                img.putpixel((x, y), c[4] if (x + y) % 3 == 0 else c[2] if y < 8 else c[1])
    return img


def circuit():
    img, g, t = new_tile(), RAMPS["vine"], RAMPS["teal"]
    for y in range(3, 13):
        for x in range(3, 13):
            img.putpixel((x, y), g[1] if x in (3, 12) or y in (3, 12) else g[2])
    for x in range(5, 11):
        img.putpixel((x, 6), t[4])
        img.putpixel((x, 9), t[3])
    img.putpixel((7, 7), RAMPS["amber"][4])
    img.putpixel((7, 8), RAMPS["amber"][3])
    return img


def dust(metal):
    """A small heap of grains."""
    c = RAMPS[metal]
    img = new_tile()
    for y in range(7, 13):
        for x in range(3 + (12 - y) // 2, 13 - (12 - y) // 2):
            img.putpixel((x, y), c[4] if (x * 3 + y) % 5 == 0 else c[3] if y < 10 else c[2])
    for x in range(4, 12):
        img.putpixel((x, 13), c[0])
    return img


def plate(metal):
    c = RAMPS[metal]
    img = new_tile()
    for y in range(5, 12):
        for x in range(2, 14):
            img.putpixel((x, y), c[4] if y == 5 else c[2] if y < 10 else c[1])
    return img


def charcoal():
    img = lump("coal", ((5, 7), (8, 9), (10, 7)))
    for p in ((6, 5), (9, 11)):
        img.putpixel(p, RAMPS["bark"][1])
    return img


def pick(head):
    img, c = new_tile(), RAMPS[head]
    for i in range(2, 14):
        img.putpixel((i, 15 - i), RAMPS["wood"][3])
    for k in range(-4, 5):
        x, y = 8 + k, 3 + abs(k) // 2 + (2 if abs(k) > 2 else 0) - 0
        img.putpixel((min(15, max(0, x)), y), c[4 if k < 0 else 3])
        img.putpixel((min(15, max(0, x)), y + 1), c[1])
    return img


def boat():
    img, c = new_tile(), RAMPS["wood"]
    for y, x0, x1, shade in ((7, 1, 15, 4), (8, 2, 14, 2), (9, 2, 14, 0), (10, 3, 13, 2), (11, 4, 12, 1)):
        for x in range(x0, x1):
            img.putpixel((x, y), c[shade])
    for i in range(3, 8):
        img.putpixel((i + 2, i), c[3])
    return img


def compost():
    """堆肥：一小堆深色腐土，里面露出几截绿梗。"""
    img, c, leaf = new_tile(), RAMPS["bark"], RAMPS["leaf"]
    for y, x0, x1 in ((6, 6, 10), (7, 5, 11), (8, 4, 12), (9, 3, 13), (10, 2, 14), (11, 2, 14), (12, 3, 13)):
        for x in range(x0, x1):
            img.putpixel((x, y), c[(x * 3 + y * 5) % 3 + (1 if y < 9 else 0)])
    for x, y in ((5, 9), (6, 8), (9, 7), (10, 10), (11, 9), (7, 11)):
        img.putpixel((x, y), leaf[3])
    return img


def wooden_door():
    """Hand-drawn 16x16 wooden door with recessed panels, hinges and dark handle."""
    w, b, k = RAMPS["wood"], RAMPS["bark"], RAMPS["coal"]
    img = new_tile()
    for y in range(1, 15):
        for x in range(3, 13):
            if y == 14 or x == 12:
                color = b[0]
            elif y == 1 or x == 3:
                color = b[1]
            elif y in (2, 7):
                color = w[3]
            elif y in (8, 13):
                color = w[2]
            elif x == 4:
                color = w[3]
            elif x == 11:
                color = w[2]
            elif y in (3, 9) or x == 5:
                color = w[0]
            elif y in (6, 12) or x == 10:
                color = w[3]
            else:
                color = w[1] if (x + y) % 2 == 0 else w[2]
            img.putpixel((x, y), color)
    for y in (4, 11):
        img.putpixel((3, y), k[1])
    img.putpixel((10, 7), k[2])
    img.putpixel((10, 8), k[0])
    img.putpixel((9, 8), k[1])
    return img


def bed_icon():
    """Hand-drawn 16x16 wooden bed with teal quilt and cream bolster."""
    w, b, r, c = RAMPS["wood"], RAMPS["bark"], RAMPS["teal"], RAMPS["snow"]
    img = new_tile()
    # Wooden frame and legs
    for x in range(1, 15):
        img.putpixel((x, 11), w[1])
        img.putpixel((x, 12), b[0])
    for lx in (2, 13):
        img.putpixel((lx, 13), b[0])
    # Headboard
    for y in range(5, 11):
        img.putpixel((1, y), b[1])
        img.putpixel((2, y), w[2])
    # Pillow
    for y in range(7, 11):
        for x in range(3, 6):
            img.putpixel((x, y), c[3] if y == 7 else c[2])
    # Blanket
    for y in range(7, 11):
        for x in range(6, 15):
            if y == 7:
                img.putpixel((x, y), r[3])
            elif y == 10 or x == 14:
                img.putpixel((x, y), r[0])
            else:
                img.putpixel((x, y), r[2] if (x + y) % 2 == 0 else r[1])
    return img


def base_shape_icons(t):
    """Slabs, stairs, the fence and gate, dyes, cloth and carpets of the survival base."""
    def shape(tex, *boxes):
        return iso_parts([{"from": lo, "to": hi, "faces": {"all": tex}} for lo, hi in boxes], t.__getitem__, t[tex].width)

    slab, props = ((0, 0, 0), (16, 8, 16)), lantern_blocks()
    out = {}
    for material, tex in (("plank", "planks"), ("cobble", "rubble"), ("stone", "stone")):
        out[material + "_slab"] = shape(tex, slab)
        out[material + "_stairs"] = shape(tex, slab, ((0, 8, 8), (16, 16, 16)))
    for name in ("stool", "lantern"):
        out[name] = iso_parts(props[name]["parts"]["boxes"], t.__getitem__, t["planks"].width)
    ties = tuple(((2, 0, z), (14, 1, z + 2)) for z in (2, 7, 12))
    for key, metal in (("rail", "bar_iron"), ("rail_booster", "carpet_orange")):
        out[key] = shape(metal, ((4, 1, 0), (6, 3, 16)), ((10, 1, 0), (12, 3, 16)), *ties)
    out["cart"] = shape("bar_iron", ((2, 2, 3), (14, 4, 13)), ((2, 4, 3), (14, 10, 5)), ((2, 4, 11), (14, 10, 13)),
                        ((2, 4, 5), (4, 10, 11)), ((12, 4, 5), (14, 10, 11)))
    out["saddle"] = shape("carpet_red", ((3, 7, 4), (13, 10, 12)), ((3, 10, 4), (13, 12, 6)),
                          ((3, 3, 7), (4, 7, 9)), ((12, 3, 7), (13, 7, 9)))
    out["fence_wood"] = shape("ladder_rail", ((2, 0, 6), (5, 16, 10)), ((11, 0, 6), (14, 16, 10)),
                              ((0, 4, 7), (16, 7, 9)), ((0, 10, 7), (16, 13, 9)))
    out["fence_gate_wood"] = shape("ladder_rail", ((0, 0, 6), (2, 16, 10)), ((14, 0, 6), (16, 16, 10)),
                                   ((2, 4, 7), (14, 7, 9)), ((2, 10, 7), (14, 13, 9)), ((7, 4, 7), (9, 13, 9)))
    for color in ("white", "black", "red", "orange", "yellow", "green", "blue", "purple"):
        dye = "violet" if color == "purple" else color
        out["dye_" + dye] = _dye(t["carpet_" + color])
        out["cloth_" + color] = iso_cube(t["cloth_" + color], t["cloth_" + color])
        out.update(glass_icons(t["glass_" + color], "_" + color))
        out["carpet_" + color] = shape("carpet_" + color, ((0, 0, 0), (16, 2, 16)))
    return out


def _dye(cloth):
    """A small heap of pigment in the colour of the cloth it dyes."""
    img = lump("slate")
    tone = cloth.resize((1, 1)).convert("RGBA").getpixel((0, 0))[:3]
    for y in range(img.height):
        for x in range(img.width):
            if img.getpixel((x, y))[3]:
                light = 1.2 if y < 7 else 1.0 if y < 10 else 0.75
                img.putpixel((x, y), (*(min(255, int(c * light)) for c in tone), 255))
    return img


def item_icons(tiles):
    t = tiles
    icons = {
        "log": iso_cube(t["log_top"], t["log_side"]),
        "plank": iso_cube(t["planks"], t["planks"]),
        "stone": iso_cube(t["stone"], t["stone"]),
        "cobble": iso_cube(t["rubble"], t["rubble"]),
        "sand": iso_cube(t["sand"], t["sand"]),
        "dirt": iso_cube(t["dirt"], t["dirt"]), "gravel": iso_cube(t["gravel"], t["gravel"]),
        "leaves": iso_cube(t["leaves"], t["leaves"]), "snow": iso_cube(t["snow"], t["snow"]),
        "red_sand": iso_cube(t["red_sand"], t["red_sand"]),
        "tin_ore": ore_lump("tin"), "zinc_ore": ore_lump("zinc"), "nickel_ore": ore_lump("nickel"),
        "sulfur": lump("sulfur", ((6, 6), (9, 8))), "quartz": lump("quartz", ((6, 6), (9, 8))),
        **glass_icons(t["glass"]),
        "torch": t["torch"],
        "generator": iso_cube(t["generator_top"], t["generator_front"], t["generator_side"]),
        "press": iso_cube(t["press_top"], t["press_front"], t["press_side"]),
        "stick": stick(), "coal": lump("coal", ((6, 6), (9, 8))),
        "copper_ore": ore_lump("copper"), "iron_ore": ore_lump("iron"),
        "copper_ingot": ingot("copper"), "iron_ingot": ingot("iron"),
        "charcoal": charcoal(), "copper_dust": dust("copper"), "iron_dust": dust("iron"),
        "copper_plate": plate("copper"), "iron_plate": plate("iron"),
        "crusher": iso_cube(t["press_top"], t["press_front"], t["press_side"]),
        "battery": iso_cube(t["tank_top"], t["tank_side"], t["tank_side"]),
        "gear": gear(), "wire": wire(), "circuit": circuit(),
        "wooden_pick": pick("wood"), "copper_pick": pick("copper"), "iron_pick": pick("iron"),
        "bronze_pick": pick("bronze"), "bronze_axe": axe("bronze"), "bronze_shovel": shovel("bronze"),
        "casting_bed": iso_cube(t["casting_sand"], t["planks"]), "bronze_bell": bell_icon(), "wooden_door": wooden_door(),
        "wooden_axe": axe("wood"), "copper_axe": axe("copper"), "iron_axe": axe("iron"),
        "wooden_shovel": shovel("wood"), "copper_shovel": shovel("copper"),
        "iron_shovel": shovel("iron"),
        "shears": shears(), "compost": compost(), "village_invite": invite_icon(),
        "bed": bed_icon(),
        "boat": boat(),
    }
    icons.update(base_shape_icons(t))
    icons.update(survival_icons(t))
    icons.update(tier1_icons(t))
    icons.update(bucket_icons())
    icons.update(fishing_icons())
    icons.update(survey_icons())
    icons.update(solar_icons())
    return icons
