"""Which surface every block tile has. The first matching line wins; a tile that no line
matches stops the generator with its name, so a new tile never goes out without a surface."""
import re

from PIL import Image

from pack_surface_kinds import flat, glowing, grain, hearth, jointed, lamp, ore, shell
from pack_tech_surfaces import tech_surface

ROCK, WOOD, CLOTH, GLASS = grain(40, 56), jointed(48, 80), grain(16, 16, 3), flat(240)
NO_MAP = re.compile(r"water|lava|tag_icon_\d+")  # drawn by the water and lava passes, or an overlay of the plate below
RULES = [(re.compile(p), kind) for p, kind in (
    # ground
    (r"(deep_|moss_|lime)?stone|(cooled_)?basalt|bedrock|rubble|gravel|(slag|glassy)_rock|clump_(rock|crust)|reef_(crystal|slag)_rock"
     r"|realm_ground_\d|regolith_t\d|vault_slate|deco_aged_cobble|coal_block|soot|biome_surface_(gravel_flat|riverbank)|outcrop_.*|specialty_reef_.*", ROCK),
    (r"dirt|topsoil_loam|soil_(bog|humus)|permafrost|reef_tundra_soil|farmland(_rich)?_top|planter_bed_top|biome_surface_[a-z_]+_side", grain(48, 24)),
    (r"silt|clay|biome_surface_wetland", grain(40, 56, wet=215)),
    (r"(red_)?sand|vacuum_dust|concrete|terracotta|sandstone|dye_[a-z]+|sponge", grain(20, 40, 3)),
    (r"snow|biome_surface_snow_ridge", grain(20, 96, 3)),
    (r"grass_top|grass_side_overlay|biome_surface_[a-z_]+", grain(32, 40)),
    (r"volcanic_glass|ice", flat(232)),
    # built
    (r"brick|ruin_brick(_cracked)?|deco_(aged|stone|star_ceramic)_brick|vault_slate_brick|furnace_side|plant_plate_brick", jointed(64, 88)),
    (r"planks(_[a-z]+)?|harmony_wood_planks|reef_bridge_plank|bench_board|workbench_(side|top|drawer|edge|leg)|dark_wood|table_top|ladder_(rail|wood)|rope_ladder"
     r"|torch_stick|door_(oak_lower|oak_upper|wood_leaf|lock)|hatch_wood|drawer_front_\d|cabinet_front|empty_frame|planter_bed_side|notice_board|louver"
     r"|chest_(front|side|top)|skep_(front|side)|warning_sign", WOOD),
    (r"tile_ceramic|ceramic_tile|kitchen_floor|stripe_floor|deco_(floor|glyph_floor)|vault_(slate_tile|floor|floor_cracked)|ruin_floor|sink_top", jointed(32, 200)),
    (r"marble|deco_quartz_.*|deco_star_ceramic_.*|deco_(pillar|resolver_pillar|vault_pillar)_.*|vault_(wall|ceiling)(_cracked)?|deco_(wall|dense_atlas_wall)"
     r"|ruin_(pillar_side|pillar_top|stair|marker)|realm_seal_stone|dam_wall_block|wax", grain(16, 170, 3)),
    (r"iron_block|copper_block|harmony_alloy_block|deco_(catalyst|primal|stellar)_alloy_block|metal_block|plate|door_steel_leaf|ruin_door_t\d|safe_front|floor_grate"
     r"|chest_(copper|iron|t3)_.*|freq_chest_.*|deco_[a-z]+_alloy_.*|plant_plate", jointed(40, 188, metal=255)),
    (r"bar_[a-z]+|iron_bar|grate_[a-z]+|gold_bar|gold_plaque|chest_latch|wire_strip|tag_plate_edge|exp_sluice", flat(196, metal=255)),
    (r"hazard", flat(120)),
    (r"glass(_pigmented)?|deco_(glass|void_glass_block)|reinforced_glass_t\d|vault_glass|plant_window", GLASS),
    (r"carpet_[a-z]+|blanket|linen|burlap|curtain_cloth|rope|hay_bale_(side|top)|door_paper|target|painting|map_chart|flow_arrow", CLOTH),
    # light
    (r"torch|torch_flame|furnace_fire|lamp_glow|deco_glow_stone|vault_glass_lit|vault_panel_lit_(bright|dark)|cable_t\d_glow|vault_line_light(_[a-z]+)?_glow"
     r"|realm_gate_core", glowing(120, 0.35)),
    (r"(industrial|deco|deco_crystal|deco_star|deco_resolver_ring|vault_crystal)_lamp|lamp_(red|green|white|grow)|exp_lamp_on|signal_l(ed|amp)_(on|busy)", lamp(190)),
    (r"lamp_off|exp_lamp_off|signal_l(ed|amp)", flat(190)),
    # crystals
    (r"crystal_seed|deco_crystal_block|vault_(crystal|prism)_[a-z]+|specialty_red_crystal", grain(24, 225, 3)),
    # plants
    (r"leaves(_[a-z_]+)?|petals(_more)?_clump", grain(48, 72)),
    (r"log(_[a-z]+)?_side|harmony_wood_log_side|cactus_side|wild_giant_tree", grain(56, 32, 3)),
    (r"log(_[a-z]+)?_top|harmony_wood_log_end|cactus_top", grain(24, 56, 3)),
    (r"wild_hive(_[a-z]+)?_(front|side)", grain(40, 90)),
    (r"glow_fern|spore_bulb|specialty_deep_glow_lichen|specialty_far_slag_bloom", glowing(60)),
    (r"wild_.*|flora_.*|flower_.*|bloom_.*|bog_flower|cattail|dry_(bush|tuft)|fern|grass_tuft|ice_bloom|lavender|leaf_vine|needle_shrub|pine_sprout|reed|sapling_.*"
     r"|sea_grass|shroom_.*|shrub|snow_tuft|specialty_.*|tall_grass|thorn_shrub|cactus_flower|gas_vent|spring|[a-z_]+_sward", flat(64)),
    # tubes
    (r"(cable|pipe|fluid_pipe)_t\d_(rail|cube|core|arm)|tube_ring_t\d|vault_line_(light|trunk)(_[a-z]+)?_(rail|arm|core|cube)", flat(180)),
    (r"(fluid_)?pipe_t\d_glow|vault_line_trunk(_[a-z]+)?_glow", flat(230)),
    (r"signal_wire(_[a-z]+)?", flat(120)),
    # machines
    (r"signal_(case|top_[a-z0-9_]+)", shell(150, lit=False)),
    (r"solar_panel_t1_top", flat(235)),
    (r"plant_(core|coil|controller)_(front|side|top)|exp_(depot|locker|pump)", shell(150, lit=False)),
    (r"furnace_front|smelting_furnace_t1_front", hearth(80)),
    (r"smelting_furnace_t1_(side|top)", shell(80, lit=False)),
    (r"(assembler|battery|camera|command_post|cooler_t2|cooling_rack|crusher|electrolyzer_t1|former_t1|fractionator_t\d|generator|lathe_t1|press|rack|still_t1|warehouse"
     r"|water_pump_t1|wire_drawer_t1|steam_[a-z]+|tank|plant_[a-z_]+|vault_[a-z0-9_]+|solar_panel_t1)_(front|side|top)|vault_[a-z_]+|door_airlock|realm_gate_frame"
     r"|vault_(side|top)_[a-z]+", shell(170)),
)]
METAL_ORES = re.compile(r"ore_(bauxite|chromium|copper|gold|iron|lead|nickel|tin|uranium|zinc)")


def _mineral(tile, host):
    art, rock = tile.load(), host.load()
    return lambda x, y: sum(abs(art[x, y][i] - rock[x, y][i]) for i in range(3)) > 40


def surface_of(name, tile, classic, by_art, looks):
    """The map of `tile`. `classic(name)` is the 16 px tile of the same pack family; `by_art` says that `tile`
    was painted on its own. Otherwise it shows the classic drawing, and shares its map pixel for pixel. `looks` comes from `pack_tech_blocks.surface_looks`."""
    if NO_MAP.fullmatch(name):
        return None
    if name in looks:
        return _grow(tech_surface(*looks[name]), tile.size)
    if name.startswith(("ore_", "vault_ore_")):
        host = classic("stone") if name[:4] == "ore_" and not name.startswith("ore_root") else None
        art = classic(name)
        out = ore(200, 255 if METAL_ORES.fullmatch(name) else 0, ROCK)(art, _mineral(art, host)) if host else grain(40, 90)(art)
        if by_art and host:  # the rock follows the pack's own drawing, the mineral keeps its place
            spots, rock = Image.new("L", art.size), ROCK(tile)
            test, px = _mineral(art, host), spots.load()
            for y in range(art.height):
                for x in range(art.width):
                    px[x, y] = 255 if test(x, y) else 0
            rock.paste(_grow(out, tile.size), (0, 0), spots.resize(tile.size, Image.NEAREST))
            return rock
        return _grow(out, tile.size)
    kind = next((kind for pattern, kind in RULES if pattern.fullmatch(name)), None)
    if kind is None:
        raise ValueError(f"no surface rule for texture {name}")
    return kind(tile) if by_art else _grow(kind(classic(name)), tile.size)


def _grow(img, size):
    """Enlarged pixel by pixel and channel by channel, so no value is mixed or multiplied by height."""
    return img if img.size == tuple(size) else Image.merge("RGBA", [c.resize(size, Image.NEAREST) for c in img.split()])
