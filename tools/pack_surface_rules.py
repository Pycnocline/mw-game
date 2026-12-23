"""Which surface every block tile has. The first matching line wins; a tile that no line
matches stops the generator with its name, so a new tile never goes out without a surface."""
import re

from PIL import Image

from pack_surface_ground import drifts, ripples, rock, soil, studded
from pack_surface_kinds import brushed, checkered, flat, framed_light, glowing, grain, hearth, jointed, lamp, lit, paned, shell, strapped, tube
from pack_tech_surfaces import tech_surface


def by_size(coarse, fine):
    """One kind for the 16 px drawing of a tile and another for a finer drawing that looks different."""
    return lambda tile: (coarse if tile.width <= 16 else fine)(tile)


ROCK, CLOTH, GLASS = rock(32, 44), grain(16, 16, 3), flat(240)
BRICK = jointed(60, 56, lift=12, vary=50, fiber=1)
WOOD = jointed(15, 60, lift=3, vary=16, fiber=5)
NO_MAP = re.compile(r"water|lava|break_stage_\d+|tag_icon_\d+|rig_(cyan|ember|fire|gauge|hot|lamp_[a-z]+|light|puff|screen|smoke|spark)")  # drawn by the water and lava passes, an overlay of the plate below, or lit by the rig itself
RULES = [(re.compile(p), kind) for p, kind in (
    (r"rig_(brass|bright|bronze|coil(_across)?|copper|steel|steel_rivet|thread)", flat(150, metal=255)),
    (r"rig_(brick|stone)", BRICK),
    (r"rig_(board|darkwood|timber)", WOOD),
    (r"rig_ore", ROCK),
    (r"rig_leather", CLOTH),
    (r"rig_[a-z_]+", flat(96)),
    # ground
    (r"(deep_|moss_|lime)?stone|(cooled_)?basalt|bedrock|slag_rock|clump_(rock|crust)|reef_(crystal|slag)_rock"
     r"|realm_ground_\d|regolith_t\d|vault_slate(_tile)?|coal_block|soot|biome_surface_riverbank", ROCK),
    (r"gravel|biome_surface_gravel_flat", by_size(ROCK, jointed(40, 40, joint=0.25, lift=20, vary=40))),
    (r"outcrop_.*|specialty_reef_.*|crystal_seed", studded(ROCK)),
    (r"dirt|topsoil_loam|soil_(bog|humus)|permafrost|reef_tundra_soil|farmland(_rich)?_top|planter_bed_(top|side)|biome_surface_[a-z_]+_side", soil(20, 14)),
    (r"silt|clay", soil(16, 60)),
    (r"biome_surface_wetland", soil(16, 40, wet=0.12)),
    (r"(red_|casting_)?sand", ripples(12, 30)),
    (r"vacuum_dust", drifts(12, 24, glint=0)),
    (r"concrete|terracotta|dye_[a-z]+", drifts(8, 44, glint=0)),
    (r"sandstone", grain(10, 36)),
    (r"(wet_)?sponge", grain(60, 20, 3)),
    (r"snow|biome_surface_snow_ridge", drifts(18, 80)),
    (r"grass_top|grass_side_overlay|biome_surface_[a-z_]+", grain(14, 44)),
    (r"volcanic_glass|(pack_|blue_)?ice", flat(232)),
    (r"glassy_rock", rock(24, 170)),
    # built
    (r"rubble|deco_aged_cobble", jointed(84, 44, joint=0.2, lift=26, vary=36, fiber=1)),
    (r"brick|ruin_brick|steam_boiler_side|deco_(aged|stone|star_ceramic)_brick|furnace_side|plant_plate_brick|deco_wall|ruin_(marker|stair)",
     BRICK),
    (r"ruin_brick_cracked", jointed(60, 56, joint=0.32, lift=12, vary=50, fiber=1)),
    (r"vault_slate_brick", by_size(ROCK, BRICK)),
    (r"kitchen_floor", checkered(44, 200)),
    (r"ruin_pillar_(side|top)|deco_dense_atlas_wall", jointed(40, 60, lift=4, vary=16, fiber=1)),
    (r"door_oak_upper", paned(WOOD)),
    (r"sink_top", paned(flat(180), (3, 3, 13, 13))),
    (r"door_steel_leaf", paned(brushed(48, 176), (4, 3, 12, 6))),
    (r"tank_side", paned(shell(170), (5, 3, 13, 13))),
    (r"dark_wood", grain(28, 56, 3)),
    (r"chest(_copper)?_(front|side|top)", strapped(WOOD)),
    (r"planks(_[a-z]+)?|harmony_wood_planks|reef_bridge_plank|bench_board|workbench_(side|top|drawer|edge|leg)|table_top|ladder_(rail|wood)|rope_ladder"
     r"|torch_stick|door_(oak_lower|wood_leaf)|hatch_wood|drawer_front_\d|cabinet_front|empty_frame|notice_board|louver"
     r"|skep_(front|side)|vehicle_blade", WOOD),
    (r"tile_ceramic|ceramic_tile", jointed(44, 180, lift=6, vary=36)),
    # worn stone: polished to 180 it mirrors lamps in broken pieces
    (r"deco_(floor|glyph_floor)|vault_(floor|floor_cracked)|ruin_floor", jointed(40, 84, lift=6, vary=28)),
    (r"marble|deco_quartz_.*|deco_star_ceramic_.*|deco_(pillar|resolver_pillar|vault_pillar)_.*|vault_(wall|ceiling)(_cracked)?"
     r"|realm_seal_stone|dam_wall_block|wax", grain(16, 170, 3)),
    (r"iron_block|bronze_cast|copper_block|harmony_alloy_block|deco_(catalyst|primal|stellar)_alloy_block|metal_block|plate|door_lock|grate_[a-z]+|floor_grate"
     r"|chest_(iron|t3)_.*|chest_copper_latch|freq_chest_.*|deco_[a-z]+_alloy_.*|plant_plate", brushed(48, 176)),
    (r"bar_[a-z]+|iron_bar|gold_bar|gold_plaque|chest_latch|wire_strip|exp_sluice", flat(196, metal=255)),
    (r"lantern_(iron|side|side_hung)|hazard|warning_sign|stripe_floor|tag_plate_edge", flat(120)),
    (r"glass(_edge)?(_[a-z]+)?|deco_(glass|void_glass_block)|reinforced_glass_t\d|vault_glass|plant_window|factory_plant_(window_band|glass)", GLASS),
    (r"factory_plant_(wall|roof)", drifts(8, 60, glint=0)),
    (r"factory_plant_(column|truss|siding)", brushed(48, 176)),
    (r"factory_plant_housing", grain(8, 190, 3)),
    (r"factory_(hot|cooling)_steel", glowing(120, 0.35)),
    (r"vehicle_(cloth|seat|skin|tyre)", CLOTH),
    (r"voyage_(pad|console|tank|hull|nose|beacon|drill|mast|strut|cargo_console|rail|pod)", shell(170, screens=False)),
    (r"vehicle_flame", glowing(120, 0.35)),
    (r"(carpet|cloth)_[a-z]+|blanket|linen|burlap|curtain_cloth|rope|hay_bale_(side|top)|door_paper|target|painting|map_chart|flow_arrow", CLOTH),
    (r"tnt_(side|top)", grain(40, 120)),
    # light
    (r"tnt_lit_(side|top)", glowing(120, 0.35)),
    (r"torch|torch_flame|campfire_flame(_[a-z]+)?|furnace_fire|lamp_glow|deco_glow_stone|cable_t\d_glow|vault_line_light(_[a-z]+)?_glow"
     r"|realm_gate_core", glowing(120, 0.35)),
    (r"(industrial|deco|deco_crystal|deco_star|deco_resolver_ring)_lamp|lamp_(red|green|white|grow)|exp_lamp_on|signal_l(ed|amp)_(on|busy)|indicator_lamp(_yellow|_red)?", lamp(190)),
    (r"vault_(crystal_lamp|glass_lit|panel_lit_bright|panel_lit_dark)", framed_light(200)),
    (r"lamp_off|exp_lamp_off|signal_l(ed|amp)", flat(190)),
    # crystals
    (r"deco_crystal_block|vault_(crystal|prism)_[a-z]+|specialty_red_crystal", grain(24, 225, 3)),
    # plants
    (r"leaves(_[a-z_]+)?|petals(_more)?_clump", grain(56, 84)),
    (r"log_birch_side|cactus_side", grain(24, 28, 3)),
    (r"log(_[a-z]+)?_side|harmony_wood_log_side", grain(30, 28, 3)),  # soft bark: most of this depth is lost to its low contrast
    (r"log(_[a-z]+)?_top|harmony_wood_log_end|cactus_top", grain(30, 52, 3)),
    (r"wild_hive(_[a-z]+)?_(front|side)", grain(40, 90)),
    (r"glow_fern|spore_bulb|specialty_deep_glow_lichen|specialty_far_slag_bloom", glowing(60)),
    (r"crop_[a-z]+_s\d|crop_frame|wild_.*|flora_.*|flower_.*|bloom_.*|bog_flower|cattail|dry_(bush|tuft)|fern|grass_tuft|ice_bloom|lavender|leaf_vine|needle_shrub|pine_sprout|reed|sapling_.*"
     r"|sea_grass|shroom_.*|shrub|snow_tuft|specialty_.*|tall_grass|thorn_shrub|cactus_flower|gas_vent|spring|[a-z_]+_sward", flat(64)),
    # tubes
    (r"(cable|pipe|fluid_pipe)_t\d_(rail|cube|core|arm)|tube_ring_t\d|vault_line_(light|trunk)(_[a-z]+)?_(rail|arm|core|cube)", tube(180)),
    (r"(fluid_)?pipe_t\d_glow|vault_line_trunk(_[a-z]+)?_glow", flat(230)),
    (r"signal_wire(_[a-z]+)?", flat(120)),
    # machines
    (r"signal_(case|contact|chip_side|top_[a-z0-9_]+)", shell(150, screens=False)),
    (r"solar_panel_t[1-5]_top", flat(235)),
    (r"ruin_door_t\d", lit(ROCK, lambda p: max(p[:3]) > 170)),
    (r"plant_(coil|lattice)_(lit|ready)_(front|side|top)", lit(shell(150, screens=False), lambda p: p[2] > 150)),  # not the copper
    (r"plant_screen_(lit|ready)_(front|side)", lit(flat(220), lambda p: max(p[:3]) > 200)),  # the drawing on the glass
    (r"safe_front", shell(170, screens=False)),
    (r"plant_(core|coil|controller)_(front|side|top)|exp_(depot|locker|pump)", shell(150, screens=False)),
    (r"vehicle_(frame|brass|hub|engine_side|engine_front|motor_side|motor_front|dash)|dock_(out|in|power)_(front|side)", shell(170, screens=False)),
    (r"steam_boiler_front", hearth(BRICK)),
    (r"furnace_front|smelting_furnace_t1_front", hearth(BRICK)),
    (r"smelting_furnace_t1_(side|top)", shell(80, screens=False)),
    (r"(assembler|battery|camera|monitor|command_post|work_depot|cooler_t2|cooling_rack|crusher|electrolyzer_t1|former_t1|fractionator_t\d|generator|lathe_t1|press|rack|still_t1|warehouse"
     r"|water_pump_t1|wire_drawer_t1|steam_[a-z]+|tank|plant_[a-z_]+|vault_[a-z0-9_]+|solar_panel_t1)_(front|side|top)|vault_[a-z_]+|door_airlock|realm_gate_frame"
     r"|vault_(side|top)_[a-z]+", shell(170)),
)]
METAL_ORES = re.compile(r"ore_(chromium|copper|gold|iron|lead|nickel|tin|zinc)")


def _mineral(tile, host):
    art, rock = tile.load(), host.load()
    return lambda x, y: sum(abs(art[x, y][i] - rock[x, y][i]) for i in range(3)) > 40


def surface_of(name, tile, classic, own, by_art, looks):
    """The map of `tile`. `classic(name)` is the 16 px tile of the same pack family and `own(name)` a tile of this
    pack; `by_art` says that `tile` was painted on its own. Otherwise it shows the classic drawing, and shares its map
    pixel for pixel. `looks` comes from `pack_tech_blocks.surface_looks`."""
    if NO_MAP.fullmatch(name):
        return None
    if name in looks:
        return _grow(tech_surface(*looks[name]), tile.size)
    if name.startswith("ore_") and not name.startswith("ore_root"):
        # The rock is that of plain stone, so an ore and the stone beside it join without a step.
        art, plain = classic(name), classic("stone")
        test, rock = _mineral(art, plain), ROCK(own("stone") if by_art else plain)
        spots = Image.new("L", art.size)
        spots.putdata([255 * test(x, y) for y in range(art.height) for x in range(art.width)])
        gems = flat(200, 255 if METAL_ORES.fullmatch(name) else 0)(art)
        rock.paste(_grow(gems, rock.size), (0, 0), spots.resize(rock.size, Image.NEAREST))
        return _grow(rock, tile.size)
    if name.startswith(("ore_root", "vault_ore_")):
        return _grow(studded(ROCK)(classic(name)), tile.size)
    kind = next((kind for pattern, kind in RULES if pattern.fullmatch(name)), None)
    if kind is None:
        raise ValueError(f"no surface rule for texture {name}")
    return _raised(kind(tile)) if by_art else _grow(_raised(kind(classic(name))), tile.size)


def _raised(img):
    """Lifted as a whole until its highest pixel is at the block's face, or the tile would sit in a pit."""
    r, g, b, a = img.split()
    up = 255 - a.getextrema()[1]
    return Image.merge("RGBA", (r, g, b, a.point([min(255, v + up) for v in range(256)])))


def _grow(img, size):
    """Enlarged pixel by pixel and channel by channel, so no value is mixed or multiplied by height."""
    return img if img.size == tuple(size) else Image.merge("RGBA", [c.resize(size, Image.NEAREST) for c in img.split()])
