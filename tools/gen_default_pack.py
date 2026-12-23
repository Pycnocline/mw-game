"""Writes the default resource pack at any tile size.

Machines, cables and pipes are drawn natively at the requested size. Terrain,
items, the UI skin and the font are still 16-native art and are enlarged by an
integer factor, so a 32 or 64 pack is complete today and gets sharper as each
part is redrawn. Output is deterministic.

Usage: python3 -B tools/gen_default_pack.py [DIR] [--size 16|32|64|128]
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from pack_villager import villager_tiles
from pack_camera_blocks import camera_tiles
from pack_campfire import campfire_tiles
from pack_casting import casting_tiles
from pack_command_blocks import command_tiles
from pack_vehicle_blocks import vehicle_tiles
from pack_voyage import voyage_tiles
from pack_vehicle_kits import vehicle_kit_icons
from pack_expedition_blocks import expedition_tiles
from pack_rack import rack_icons, rack_tiles
from pack_building_blocks import building_tiles
from pack_glass import glass_tiles
from pack_chests import chest_blocks, chest_tiles
from pack_biomes import biome_tiles
from pack_block_icons import block_icons
from pack_block_rigs import rig_block_tiles, with_rigs, write_rigs
from pack_farm_blocks import farm_tiles
from pack_break import break_tiles
from pack_fallback import fallback_icons
from pack_fittings import fitting_tiles
from pack_foliage import foliage_tiles
from pack_petals import petal_tiles
from pack_grass import grass_card_tiles
from pack_lantern import lantern_tiles
from pack_food import food_icons
from pack_fluids import lava_frames
from pack_extra import extra_tiles, tube_tiles
from pack_font import build as build_font
from pack_groves import grove_tiles
from pack_gui import gui_tiles
from pack_handdrawn import NAMES as HAND, icons as hand_icons, load as load_hand
from pack_icon_kit import kit_icons
from pack_item_looks import drop_icon, table_icons
from pack_fluid_fields import FLUID_COLORS
from pack_icons_native import conduit_icons, native_icons
from pack_items import item_icons
from pack_machines import machine_tiles
from pack_machines_heavy import heavy_machine_tiles
from pack_mobs import mob_tiles
from pack_player import player_tiles
from pack_creatures import creature_tiles
from pack_icons_index import write_icons
from pack_manifest import ICON_SOURCES, blocks, write_manifests
from pack_palette import TILE, save, upscale
from pack_plant_parts import plant_part_tiles
from pack_plant_plate import plate_tiles
from pack_factory_shell import factory_tiles
from pack_signal_blocks import signal_tiles
from pack_small_models import small_tiles
from pack_steam import steam_tiles
from pack_templates import templates
from pack_vault import vault_tiles
from pack_vault_icons import vault_icons
from pack_vault_native import vault_tiles_native
from pack_terrain import terrain_tiles, water_frames
from pack_plants import plant_tiles
from pack_charge import charge_tiles
from pack_props import FLAT_ICONS, MODEL_ICONS, prop_tiles
from pack_terrain_hd import terrain_tiles_hd
from pack_tech_blocks import tech_tiles
from pack_wild_plants import wild_tiles
from pack_world_hd import world_tiles_hd
from pack_site_hd import site_tiles_hd
from pack_surfaces import maps, with_emission, write_maps
from pack_specialty import specialty_tiles
from pack_frontier_hd import frontier_tiles_hd


def registered_items():
    """Items of the content crates; a data dependency only, nothing from their code."""
    items = []
    crates = Path(__file__).resolve().parent.parent / "crates"
    for path in sorted(crates.glob("*/data/*items*.json")) + sorted(crates.glob("*/data/themes/*.json")):
        data = json.loads(path.read_text(encoding="utf-8"))
        items += [i for i in data.get("items", []) if {"key", "category", "color"} <= set(i)]
    return items


# Items that the content crates register in code or under another kind.
MORE_ITEMS = ("bread", "wooden_hoe", "trough", "pen_fence", "raw_meat", "cooked_egg", "wooden_sword", "iron_sword", "hot_iron_ingot",
              "hot_copper_ingot", "mix_glass_batch", "mix_silicon_charge", "mix_sulfur_coal", "compute_unit", "basalt_dust",
              "dense_frame", "dense_block", "dense_matrix",
              "copper_charge", "copper_matte", "blister_copper", "copper_anode", "copper_cathode", "copper_foil", "copper_busbar",
              "water_sludge", "sludge_cake",
              "cement_feed", "raw_meal", "hot_meal", "clinker_hot", "clinker", "cement",
              "silicon_brick", "pv_junction", "pv_cell", "pv_junction_coated", "pv_cell_fine")


def shard_item_keys():
    """Keys of every shard item entry; a data dependency only."""
    keys = []
    for path in sorted((Path(__file__).resolve().parent.parent / "crates").glob("*/data/shards/*/shard.json")):
        keys += [e["id"].split(":", 1)[-1] for e in json.loads(path.read_text(encoding="utf-8"))["entries"] if e.get("kind") == "item"]
    return keys


def generate(out, size=16, repaint=None):
    """`repaint(name, tile)` may replace every still block tile; icons of blocks then show the new tile."""
    if size % TILE:
        raise ValueError("size must be a multiple of 16")
    out, k = Path(out), size // TILE
    legacy = {**terrain_tiles(), **extra_tiles(), **vault_tiles(), **prop_tiles(), **campfire_tiles(), **casting_tiles(), **chest_tiles(), **building_tiles(), **glass_tiles(), **grove_tiles(), **fitting_tiles(), **voyage_tiles()}
    legacy.update(charge_tiles())
    legacy.update(vault_tiles_native(size))
    legacy.update(plant_tiles(size))  # plants are drawn natively at every size
    legacy.update(specialty_tiles(size))
    legacy.update(biome_tiles(size))
    legacy.update(wild_tiles(size))
    if size > TILE:  # terrain above 16 px is sampled finer, not enlarged
        legacy.update(terrain_tiles_hd(size))
        legacy.update(world_tiles_hd(size))
        legacy.update(site_tiles_hd(size))
        legacy.update(frontier_tiles_hd(size))
    machines = {
        **machine_tiles(size),
        **heavy_machine_tiles(size),
        **plant_part_tiles(size),
        **plate_tiles(size),
        **factory_tiles(size),
        **steam_tiles(size),
        **camera_tiles(size),
        **command_tiles(size),
        **vehicle_tiles(size),
        **tech_tiles(size, blocks()),
        **expedition_tiles(size),
        **small_tiles(size),
        **farm_tiles(size),
        **signal_tiles(size),
        **rack_tiles(size),
        **{n: upscale(i, k) for n, i in rig_block_tiles().items()},
        **lantern_tiles(size),
    }
    tubes, foliage = tube_tiles(size), {**foliage_tiles(size), **petal_tiles(size), **grass_card_tiles(size)}
    # 手绘原稿只有 16 像素，盖在同名的脚本贴图上；更大的尺寸和改画的材质包仍用脚本画。
    hand = {n: load_hand(n) for n in HAND} if size == TILE and not repaint else {}
    machines.update(hand)
    tubes.update({n: hand[n] for n in hand if n in tubes})
    if repaint:
        legacy = {n: upscale(i, size // i.width) for n, i in legacy.items()}
        legacy, machines, tubes, foliage = ({n: repaint(n, i) for n, i in group.items()} for group in (legacy, machines, tubes, foliage))
    for name, img in legacy.items():
        save(upscale(img, size // img.width), out / "textures" / "block" / (name + ".png"))
    for name, img in {**machines, **tubes}.items():
        save(img, out / "textures" / "block" / (name + ".png"))
    for name, img in foliage.items():  # two tiles wide, see pack_foliage, pack_petals and pack_grass
        save(img, out / "textures" / "block" / (name + ".png"))
    save(water_frames(size=size), out / "textures" / "block" / "water.png")
    save(lava_frames(size=size), out / "textures" / "block" / "lava.png")
    for name, img in break_tiles(size).items():
        save(img, out / "textures" / "block" / (name + ".png"))
    icon_tiles = {**{n: upscale(i, size // i.width) for n, i in legacy.items()}, **machines,
                  **tubes}  # isometric icons sample tiles at the target size
    drawn = {**item_icons(icon_tiles), **vault_icons(icon_tiles, size), **rack_icons(icon_tiles, size)}
    drawn.update({name: icon_tiles[name] for name in FLAT_ICONS})
    drawn.update(hand_icons())
    native = {**kit_icons(size), **native_icons(size, FLUID_COLORS)}  # drawn at the target size; they replace the 16-native versions
    if size > TILE:  # a turned arm texture is only clean with room to rotate
        native.update(conduit_icons(icon_tiles))
    native.update(vehicle_kit_icons(size))
    native.update(food_icons(size, shard_item_keys()))  # foods: outlined, saturated, any size
    for name in native:
        drawn.pop(name, None)
    hand_drawn = set(drawn) | set(native) | set(ICON_SOURCES)
    # Hand-drawn icons win; registered items still without one get a category fallback.
    drawn.update(fallback_icons(registered_items(), hand_drawn, size))
    for name, img in drawn.items():  # 16-native icons are enlarged, native-size ones are kept
        save(upscale(img, size // img.width), out / "textures" / "item" / (name + ".png"))
    for name, img in native.items():
        save(img, out / "textures" / "item" / (name + ".png"))
    for name, img in mob_tiles(size).items():  # mob skins ride the icon table, so the client finds them by key
        save(img, out / "textures" / "item" / (name + ".png"))
    for name, img in creature_tiles(size).items():
        save(img, out / "textures" / "item" / (name + ".png"))
    for name, img in player_tiles(size).items():
        save(img, out / "textures" / "item" / (name + ".png"))
    for name, img in villager_tiles(size).items():
        save(img, out / "textures" / "item" / (name + ".png"))
    for name, img in gui_tiles(size).items():
        save(img, out / "textures" / "gui" / (name + ".png"))
    atlas, advance = build_font()
    save(upscale(atlas, k), out / "font" / "default.png")
    # Surfaces are judged on the shipped 16 px tiles; larger tiles share those maps.
    shipped = Path(__file__).resolve().parent.parent / "assets/packs/default/textures/block"
    surfaces = maps(out / "textures" / "block", blocks(), *(() if size == TILE else (shipped, lambda name: False)))
    write_maps(out / "textures" / "block", surfaces)
    write_manifests(out, advance, size, templates(), with_rigs(with_emission(blocks(), surfaces)))
    write_rigs(out)
    # Block items without a hand-drawn icon, and every prop: an isometric view of the block itself.
    modeled = block_icons(out, registered_items(), hand_drawn, size, [*MODEL_ICONS, *chest_blocks()])
    for name, img in modeled.items():
        save(upscale(img, size // img.width), out / "textures" / "item" / (name + ".png"))
    for name, source in ICON_SOURCES.items():
        (out / "textures" / "item" / (name + ".png")).write_bytes(
            (out / "textures" / (source + ".png")).read_bytes())
    # Every other item takes a shape and a material from the table.
    done = {*drawn, *native, *modeled, *ICON_SOURCES}
    table = table_icons([k for k in dict.fromkeys([*shard_item_keys(), *MORE_ITEMS]) if k not in done], size)
    for name, img in table.items():
        save(img, out / "textures" / "item" / (name + ".png"))
    write_icons(out, size, {name: drop_icon(name) for name in table if name != "parcel"})


if __name__ == "__main__":
    args = sys.argv[1:]
    size = int(args[args.index("--size") + 1]) if "--size" in args else 16
    paths = [a for i, a in enumerate(args) if not a.startswith("--") and (i == 0 or args[i - 1] != "--size")]
    generate(paths[0] if paths else "assets/packs/default", size)
