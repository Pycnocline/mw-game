"""Tiles for the remaining registered blocks: bedrock, red sand, extra ores,
ore roots, specialty plants and utility blocks."""
from pack_machines import AMBER, STEEL, TEAL, casing
from pack_decor import decor_tiles
from pack_fluid_fields import fluid_field_tiles
from pack_parts import VAULT_LINES
from pack_tags import tag_tiles
from pack_solar import solar_tiles
from pack_strata import strata_tiles
from pack_tubes import TIERS, tube_arm, tube_core, tube_cube3d, tube_glow3d, tube_rail3d, tube_ring
from pack_palette import RAMPS, TILE, fbm, h, new_tile, noise_tile, pick
from pack_terrain import ORES, ore, stone

ROOT_COLORS = ("iron", "copper", "coal", "tin", "quartz")


def bedrock():
    img = noise_tile(RAMPS["basalt"], 301, bias=-0.15, contrast=1.9)
    for y in range(TILE):
        for x in range(TILE):
            if h(x, y, 303) > 0.93:
                img.putpixel((x, y), RAMPS["coal"][0])
    return img


def red_sand():
    r = [(min(255, int(c[0] * 0.95 + 10)), int(c[1] * 0.68), int(c[2] * 0.62), 255) for c in RAMPS["sand"]]
    return noise_tile(r, 311, bias=0.05, contrast=0.85)


def ore_root(i):
    """Ore tile with a bright glowing core: the unmined root of a deposit."""
    img = ore(ROOT_COLORS[i]) if ROOT_COLORS[i] in ORES else stone()
    ramp = RAMPS[ROOT_COLORS[i]]
    for y in range(5, 11):
        for x in range(5, 11):
            d = abs(x - 7.5) + abs(y - 7.5)
            if d <= 4:
                img.putpixel((x, y), ramp[4] if d <= 1.5 else ramp[3] if d <= 3 else ramp[2])
    for k in range(4, 12):
        img.putpixel((k, 4), RAMPS["slate"][0])
        img.putpixel((k, 11), RAMPS["slate"][0])
    return img


def crystals():
    img, c = new_tile(), RAMPS["crystal"]
    for bx, top in ((4, 6), (8, 3), (11, 7)):
        for y in range(top, 15):
            w = 1 + (y - top) // 3
            for x in range(bx - w // 2, bx + w // 2 + 1):
                if 0 <= x < TILE:
                    img.putpixel((x, y), c[4] if y == top else c[3] if x <= bx else c[1])
    return img


def vine():
    img, c = new_tile(), RAMPS["vine"]
    for x in (3, 7, 12):
        for y in range(0, 14 - (x % 5)):
            img.putpixel((x + (1 if y % 4 > 1 else 0), y), c[2])
            if y % 3 == 2:
                img.putpixel((x + 2, y), c[3])
                img.putpixel((x - 1, y + 1), c[4])
    return img


def frost_moss():
    img, c = new_tile(), RAMPS["frost"]
    for x in range(TILE):
        top = 9 + int(h(x, 0, 341) * 4)
        for y in range(top, 15):
            img.putpixel((x, y), pick(c, 0.3 + fbm(x, y, 342) * 0.7 - (y - top) * 0.04))
    return img


def glass():
    img, c = new_tile(), RAMPS["glass"]
    for i in range(TILE):
        for p in ((i, 0), (i, 15), (0, i), (15, i)):
            img.putpixel(p, c[2])
    for k in range(3, 9):
        img.putpixel((k, k - 1), c[4])
    for k in range(10, 13):
        img.putpixel((k, k - 4), c[3])
    return img


def torch():
    img = new_tile()
    for y in range(7, 15):
        img.putpixel((7, y), RAMPS["bark"][3])
        img.putpixel((8, y), RAMPS["bark"][1])
    for y, x0, x1, ci in ((3, 7, 8, 3), (4, 6, 9, 3), (5, 6, 9, 2), (6, 7, 8, 1)):
        for x in range(x0, x1 + 1):
            img.putpixel((x, y), AMBER[ci])
    img.putpixel((7, 2), AMBER[4])
    img.putpixel((7, 4), AMBER[4])
    return img


def furnace_front():
    img = noise_tile(RAMPS["slate"], 351, bias=-0.1)
    for y in range(8, 14):
        for x in range(4, 12):
            img.putpixel((x, y), RAMPS["coal"][0] if y > 9 else RAMPS["coal"][1])
    for x in range(5, 11):
        img.putpixel((x, 12), AMBER[3 if x % 2 else 4])
    for x in range(3, 13):
        img.putpixel((x, 7), RAMPS["slate"][4])
    return img


def workbench_top():
    img = noise_tile(RAMPS["wood"], 361, contrast=0.6)
    for i in range(TILE):
        for p in ((i, 0), (i, 15), (0, i), (15, i)):
            img.putpixel(p, RAMPS["bark"][1])
    for i in range(3, 13):
        img.putpixel((i, 8), RAMPS["wood"][0])
        img.putpixel((8, i), RAMPS["wood"][0])
    return img


def workbench_side():
    img = noise_tile(RAMPS["wood"], 362, contrast=0.6)
    for x in range(TILE):
        img.putpixel((x, 0), RAMPS["bark"][1])
        img.putpixel((x, 3), RAMPS["wood"][0])
    for x in (3, 12):
        for y in range(5, 16):
            img.putpixel((x, y), RAMPS["bark"][1])
    return img


def chest_front():
    img = noise_tile(RAMPS["wood"], 371, contrast=0.5)
    for x in range(TILE):
        img.putpixel((x, 0), RAMPS["bark"][0])
        img.putpixel((x, 15), RAMPS["bark"][0])
        img.putpixel((x, 6), RAMPS["bark"][0])
    for x in range(6, 10):
        for y in range(5, 9):
            img.putpixel((x, y), STEEL[3 if y < 7 else 1])
    return img


def chest_side():
    img = noise_tile(RAMPS["wood"], 372, contrast=0.5)
    for x in range(TILE):
        img.putpixel((x, 0), RAMPS["bark"][0])
        img.putpixel((x, 15), RAMPS["bark"][0])
        img.putpixel((x, 6), RAMPS["bark"][0])
    return img


def tank_side():
    img = casing(16, "side").image()
    for y in range(3, 13):
        for x in range(4, 12):
            wave = 0.3 + (0.35 if y > 6 else 0.0) + (0.1 if x % 3 == 0 else 0.0)
            img.putpixel((x, y), pick(TEAL, wave))
    for x in range(4, 12):
        img.putpixel((x, 2), STEEL[4])
        img.putpixel((x, 13), STEEL[0])
    return img


def _solid(name, size, ramp, tier):
    """Opaque textures for the 3D boxes; the `_core` and `_arm` strips stay for the 2D fallback."""
    return {name + "_rail": tube_rail3d(size, tier), name + "_cube": tube_cube3d(size, ramp, tier),
            name + "_glow": tube_glow3d(size, ramp, tier)}


def tube_tiles(size=16):
    """Tiered cables and pipes: textures named <kind>_t<tier>_core and _arm."""
    kinds = {"cable": RAMPS["amber"], "pipe": RAMPS["tubegreen"], "fluid_pipe": RAMPS["water"]}
    tiles = {}
    for kind, ramp in kinds.items():
        for tier in range(TIERS):
            tiles[f"{kind}_t{tier}_core"] = tube_core(size, ramp, tier, kind)
            tiles[f"{kind}_t{tier}_arm"] = tube_arm(size, ramp, tier, kind)
            tiles.update(_solid(f"{kind}_t{tier}", size, ramp, tier))
    for tier in range(TIERS):
        tiles[f"tube_ring_t{tier}"] = tube_ring(size, tier)
    for key, (kind, tier) in VAULT_LINES.items():  # storage lines: violet core, same black-steel lattice
        tiles[key + "_core"] = tube_core(size, RAMPS["violet"], tier, kind)
        tiles[key + "_arm"] = tube_arm(size, RAMPS["violet"], tier, kind)
        tiles.update(_solid(key, size, RAMPS["violet"], tier))
    tiles.update(tag_tiles(size))
    tiles.update(solar_tiles(size))
    return tiles


def extra_tiles():
    tiles = {"bedrock": bedrock(), "red_sand": red_sand(), "glass": glass(),
             "specialty_red_crystal": crystals(), "specialty_resin_vine": vine(),
             "specialty_frost_moss": frost_moss(), "torch": torch(),
             "furnace_front": furnace_front(), "furnace_side": noise_tile(RAMPS["slate"], 352, bias=-0.1),
             "workbench_top": workbench_top(), "workbench_side": workbench_side(),
             "chest_front": chest_front(), "chest_side": chest_side(),
             "chest_top": noise_tile(RAMPS["wood"], 373, contrast=0.5),
             "tank_side": tank_side(), "tank_top": casing(16, "top").image()}
    for i in range(5):
        tiles[f"ore_root_{i}"] = ore_root(i)
    tiles.update(decor_tiles())
    tiles.update(strata_tiles())
    tiles.update(fluid_field_tiles())
    return tiles
