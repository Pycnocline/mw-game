"""The table of building blocks: which `pack_masonry` pattern and material each one uses.

Every name is a content shard block that would otherwise show a machine shell. Names
and shapes only; the drawing lives in `pack_masonry` and `pack_terrain`."""
import pack_masonry as m
from pack_palette import RAMPS
from pack_terrain import bark, boards, cut_end

STEEL, SLATE, GLASS = RAMPS["steel"], RAMPS["slate"], RAMPS["glass"]
VIOLET, GLOW, GOLD, AMBER = RAMPS["violet"], RAMPS["glow"], RAMPS["gold"], RAMPS["amber"]
QUARTZ, CRYSTAL = RAMPS["quartz"], m.ramp("#4b3a94", "#6a55c4", "#8d7ae6", "#b5a6fa", "#e4dcff")
WHITE, BLACK = m.CREAM, m.ramp("#23252c", "#30333b", "#3d414a", "#4c515b", "#646a76")


def _cubes():
    """One tile on all six faces."""
    slate, vault, star = m.ashlar(m.ARCANE, 401), m.bricks(m.VAULT, 403), m.bricks(m.STAR, 405)
    ceiling, floor = m.ashlar(m.VAULT, 407), m.tiles(m.VAULT, 409)
    return {
        "brick": m.bricks(m.BRICK, 411), "marble": m.veined(m.MARBLE, 413), "concrete": m.smooth(m.CONCRETE, 415),
        "ceramic_tile": m.tiles(m.GLAZE, 417), "tile_ceramic": m.tiles(m.CREAM, 419), "metal_block": m.plate([*STEEL[1:], RAMPS["pearl"][3]], 421),
        "kitchen_floor": m.tiles(WHITE, 423, 8, BLACK), "sponge": m.cobbles(m.SPONGE, 425),
        "floor_grate": m.grate(STEEL, 427), "dam_wall_block": m.ashlar(m.CONCRETE, 429),
        "vault_wall": vault, "vault_wall_cracked": m.cracked(vault, m.VAULT, 431),
        "vault_floor": floor, "vault_floor_cracked": m.cracked(floor, m.VAULT, 433),
        "vault_ceiling": ceiling, "vault_ceiling_cracked": m.cracked(ceiling, m.VAULT, 435),
        "deco_stone_brick": m.bricks(m.ARCANE, 437), "deco_wall": slate, "deco_floor": m.tiles(m.ARCANE, 439),
        "deco_glyph_floor": m.glyph(m.tiles(m.ARCANE, 439, 16), VIOLET),
        "deco_aged_brick": m.bricks(m.AGED, 441), "deco_aged_cobble": m.cobbles(m.AGED, 443),
        "deco_quartz_block": m.veined(QUARTZ, 445), "deco_quartz_chiseled": m.chiseled(QUARTZ, 447),
        "deco_crystal_block": m.veined(CRYSTAL, 449), "deco_glow_stone": m.cobbles(AMBER, 451),
        "deco_lamp": m.lamp(m.ARCANE, 453, AMBER), "deco_crystal_lamp": m.lamp(m.ARCANE, 455, VIOLET),
        "deco_star_ceramic_block": m.smooth(m.STAR, 457), "deco_star_ceramic_brick": star,
        "deco_star_ceramic_cracked": m.cracked(star, m.STAR, 459), "deco_star_ceramic_overgrown": m.overgrown(star, 461),
        "deco_star_ceramic_chiseled": m.chiseled(m.STAR, 463, GOLD), "deco_star_lamp": m.lamp(m.STAR, 465, GOLD),
        "deco_resolver_ring_lamp": m.lamp(STEEL, 467, GLOW),
        "deco_stellar_alloy_block": m.plate(m.STELLAR, 469), "deco_stellar_alloy_grate": m.grate(m.STELLAR, 471),
        "deco_catalyst_alloy_block": m.plate(m.CATALYST, 473), "deco_catalyst_alloy_grate": m.grate(m.CATALYST, 475),
        "deco_primal_alloy_block": m.plate(m.PRIMAL, 477), "deco_primal_alloy_grate": m.grate(m.PRIMAL, 479),
        "harmony_alloy_block": m.plate(m.HARMONY, 481), "deco_dense_atlas_wall": m.chiseled(m.VOID, 483, GLOW),
        "harmony_wood_planks": boards(m.HARMONY, 485), "planks_resin": boards(m.RESIN, 487),
        "industrial_lamp": m.lamp(STEEL, 489, AMBER),
    }


def _panes():
    """Glass: drawn in the see-through pass, where panes of one kind join without inner faces."""
    out = {f"reinforced_glass_t{t}": m.glass(GLASS, 0, edge) for t, edge in
           enumerate((STEEL, RAMPS["copper"], GOLD, VIOLET), 1)}
    out.update({"glass_pigmented": m.glass(RAMPS["crystal"], 0), "deco_glass": m.glass(VIOLET, 0, m.ARCANE),
                "deco_void_glass_block": m.glass(VIOLET, 0, m.VOID)})
    return out


# Upright blocks: (side tile, end tile).
def _columns():
    def shaft(r, seed):
        return m.pillar(r, seed), m.chiseled(r, seed + 1)
    return {
        "deco_pillar": shaft(m.ARCANE, 501), "deco_quartz_pillar": shaft(QUARTZ, 503),
        "deco_star_ceramic_pillar": shaft(m.STAR, 505), "deco_primal_alloy_pillar": shaft(m.PRIMAL, 507),
        "deco_vault_pillar": shaft(m.VAULT, 509), "deco_resolver_pillar": shaft(STEEL, 511),
        "harmony_wood_log": (bark(m.HARMONY, 513), cut_end(m.HARMONY, m.CREAM, 515)),
    }


# Partial shapes borrow the tile of a full block: (tile, boxes).
SLAB = [([0, 0, 0], [16, 8, 16])]
STEPS = SLAB + [([0, 8, 8], [16, 16, 16])]
SHAPES = {"deco_slab": ("deco_stone_brick", SLAB), "deco_stairs": ("deco_stone_brick", STEPS),
          "deco_crystal_slab": ("deco_crystal_block", SLAB), "deco_aged_slab": ("deco_aged_brick", SLAB)}


def building_tiles():
    out = {**_cubes(), **_panes()}
    for name, (side, end) in _columns().items():
        out[name + "_side"], out[name + "_end"] = side, end
    return out


# Survival base shapes; their geometry comes from the game, so only the tiles are named here.
BASE_SHAPES = {"plank": "planks", "cobble": "rubble", "stone": "stone"}
CLOTH = ("white", "black", "red", "orange", "yellow", "green", "blue", "purple")


def _base_blocks():
    out = {f"{m}_{s}": {"model": "faces", "faces": {"all": t}} for m, t in BASE_SHAPES.items() for s in ("slab", "stairs")}
    out.update({f"cloth_{c}": {"model": "faces", "faces": {"all": "carpet_" + c}} for c in CLOTH})
    out["ladder_wood"] = {"model": "faces", "faces": {"all": "ladder_rail"}}
    out.update(_props())
    return out


def _props():
    """The stool and the open-work lantern; a hanging lantern has its own entry and a chain."""
    def box(lo, hi, tex):
        return {"from": lo, "to": hi, "faces": {"all": tex}}

    def lantern(y):
        posts = [box([x, y + 1, z], [x + 1, y + 10, z + 1], "bar_iron") for x in (4, 11) for z in (4, 11)]
        caps = [box([4, y, 4], [12, y + 1, 12], "bar_iron"), box([4, y + 10, 4], [12, y + 11, 12], "bar_iron"),
                box([6, y + 11, 6], [10, y + 13, 10], "bar_iron")]
        return [*caps, *posts, box([6, y + 1, 6], [10, y + 6, 10], "lamp_glow")]

    def entry(boxes, tex):
        return {"model": "faces", "render": "cutout", "faces": {"all": tex}, "parts": {"boxes": boxes}}

    legs = [box([x, 0, z], [x + 2, 7, z + 2], "dark_wood") for x in (3, 11) for z in (3, 11)]
    return {"stool": entry([box([3, 7, 3], [13, 9, 13], "planks"), *legs], "planks"),
            "lantern": entry(lantern(0), "bar_iron"),
            "lantern_hanging": entry([*lantern(2), box([7.5, 15, 7.5], [8.5, 16, 8.5], "bar_iron")], "bar_iron")}


def building_blocks():
    b = {name: {"model": "faces", "faces": {"all": name}} for name in _cubes()}
    b.update({name: {"model": "faces", "render": "translucent", "faces": {"all": name}} for name in _panes()})
    for name in _columns():
        b[name] = {"model": "faces", "faces": {"side": name + "_side", "up": name + "_end", "down": name + "_end"}}
    b.update(_base_blocks())
    for name, (look, boxes) in SHAPES.items():
        b[name] = {"feature": "factory", "model": "faces", "faces": {"all": look}, "parts": {"boxes": [
            {"from": lo, "to": hi, "faces": {"all": look}} for lo, hi in boxes]}}
    return b
