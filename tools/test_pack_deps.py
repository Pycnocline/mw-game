"""Layer table for the pack tools: which pack_* modules each module may import."""
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


# Allowed imports between pack tool modules: a layered graph with no cycles, so a
# module can be rewritten or reassigned without touching its neighbors.
ALLOWED = {
    "pack_palette": set(), "pack_fishing": set(), "pack_campfire": {"pack_palette"}, "pack_casting": {"pack_palette"}, "pack_canvas": set(), "pack_font": set(), "pack_compose": set(),
    "pack_iso": {"pack_palette"}, "pack_templates": {"pack_palette"}, "pack_gui": {"pack_palette", "pack_canvas"},
    "pack_terrain": {"pack_palette"}, "pack_terrain_hd": {"pack_palette", "pack_terrain", "pack_decor"},  "pack_frontier_hd": {"pack_palette", "pack_terrain_hd", "pack_frontier"}, "pack_specialty": {"pack_palette", "pack_plants", "pack_frontier"}, "pack_site_hd": {"pack_palette", "pack_terrain_hd", "pack_strata", "pack_ruins"}, "pack_world_hd": {"pack_palette", "pack_terrain_hd", "pack_world"}, "pack_plants": {"pack_palette", "pack_canvas"}, "pack_vault_native": {"pack_palette", "pack_surface", "pack_terrain_hd", "pack_vault", "pack_vault_ae"}, "pack_vault_ae": {"pack_palette", "pack_surface"}, "pack_icons_native": {"pack_palette", "pack_canvas", "pack_icon_kit"}, "pack_machines": {"pack_palette", "pack_surface"},
    "pack_icon_kit": {"pack_palette", "pack_canvas"},
    "pack_rig_kit": set(), "pack_rig_tiles": {"pack_palette"}, "pack_rigs_small": {"pack_rig_kit"},
    "pack_rigs_medium": {"pack_rig_kit"}, "pack_rigs_large": {"pack_rig_kit"}, "pack_rigs_ages": {"pack_rig_kit"},
    "pack_rigs_steel": {"pack_rig_kit"}, "pack_rigs_vast": {"pack_rig_kit"}, "pack_rigs_works": {"pack_rig_kit"},
    "pack_rigs_mill": {"pack_rig_kit", "pack_rigs_works"}, "pack_rigs_iron": {"pack_rig_kit", "pack_rigs_works"},
    "pack_rigs_steelworks": {"pack_rig_kit", "pack_rigs_works", "pack_rigs_iron"}, "pack_block_rigs": {"pack_rig_tiles"},
    "pack_rigs_early": {"pack_rig_kit"}, "pack_rigs_chip": {"pack_rig_kit"}, "pack_rigs_voyage": {"pack_rig_kit"},
    "pack_rigs_package": {"pack_rig_kit", "pack_rigs_chip"},
    "pack_rigs_battery": {"pack_rig_kit", "pack_rigs_chip"},
    "pack_rigs_assembly": {"pack_rig_kit", "pack_rigs_chip", "pack_rigs_works"},
    "pack_surface": {"pack_palette", "pack_canvas"},
    "pack_tubes": {"pack_palette", "pack_canvas"},
    "pack_icons_survival": {"pack_palette", "pack_iso"},
    "pack_icons_tier1": {"pack_palette", "pack_iso"},
    "pack_buckets": {"pack_palette"},
    "pack_machines_heavy": {"pack_palette", "pack_machines"},
    "pack_world": {"pack_palette", "pack_terrain"}, "pack_biomes": {"pack_palette", "pack_terrain_hd"},
    "pack_petals": {"pack_palette", "pack_plants", "pack_wild_plants"},
    "pack_fluids": {"pack_palette"}, "pack_grass": {"pack_palette", "pack_biomes"}, "pack_foliage": {"pack_palette", "pack_biomes", "pack_groves"},
    "pack_ruins": {"pack_palette"},
    "pack_frontier": {"pack_palette"},
    "pack_fallback": {"pack_palette", "pack_compose", "pack_iso", "pack_icon_kit"},
    "pack_block_icons": {"pack_palette", "pack_iso", "pack_iso_parts"},
    "pack_chests": {"pack_palette", "pack_terrain"}, "pack_props": {"pack_palette", "pack_terrain", "pack_chests"}, "pack_charge": {"pack_palette"},
    "pack_iso_parts": {"pack_palette", "pack_iso"}, "pack_masonry": {"pack_palette", "pack_chests"},
    "pack_fittings": {"pack_palette", "pack_masonry", "pack_chests", "pack_terrain"}, "pack_fixture_blocks": set(),
    "pack_glyphs": {"pack_palette"},
    "pack_tech_rules": set(), "pack_plant_rules": set(), "pack_conveyor": set(),
    "pack_tech_looks": {"pack_canvas", "pack_glyphs", "pack_palette", "pack_surface", "pack_tubes"},
    "pack_tech_blocks": {"pack_groves", "pack_palette", "pack_plant_rules", "pack_tech_rules", "pack_tech_looks"},
    "pack_wild_plants": {"pack_palette", "pack_plants", "pack_groves", "pack_masonry"},
    "pack_building_blocks": {"pack_lantern", "pack_palette", "pack_masonry", "pack_terrain"}, "pack_groves": {"pack_palette", "pack_masonry", "pack_terrain"},
    "pack_fluid_fields": {"pack_palette"},
    "pack_hand_tools": {"pack_palette"},
    "pack_vehicle_kits": {"pack_palette", "pack_canvas"},
    "pack_voyage": {"pack_palette"},
    "pack_villager": {"pack_palette", "pack_canvas"},
    "pack_lantern": {"pack_palette", "pack_fixture_blocks"},
    "pack_items": {"pack_villager", "pack_lantern", "pack_fishing", "pack_casting", "pack_hand_tools", "pack_palette", "pack_iso", "pack_iso_parts", "pack_icons_survival", "pack_icons_tier1", "pack_solar", "pack_buckets",
                  "pack_fluid_fields"},
    "pack_solar": {"pack_palette", "pack_canvas"},
    "pack_extra": {"pack_palette", "pack_terrain", "pack_machines", "pack_tubes", "pack_tags", "pack_decor", "pack_strata", "pack_solar", "pack_parts", "pack_fluid_fields", "pack_world", "pack_ruins", "pack_frontier", "pack_fluids"},
    "pack_vault": {"pack_palette"}, "pack_vault_icons": {"pack_palette", "pack_iso", "pack_vault", "pack_vault_shapes"}, "pack_vault_shapes": {"pack_palette", "pack_canvas"},
    "pack_icons_index": set(), "pack_food": {"pack_canvas"}, "pack_mobs": {"pack_palette", "pack_canvas"}, "pack_steam": {"pack_palette", "pack_canvas", "pack_steam_parts"}, "pack_steam_parts": {"pack_parts"},
    "pack_parts": set(), "pack_tags": {"pack_palette", "pack_canvas", "pack_tag_icons"},
    "pack_tag_icons": {"pack_palette", "pack_canvas"},
    "pack_decor": {"pack_palette"}, "pack_strata": {"pack_palette", "pack_terrain"}, "pack_decor_blocks": set(),
    "pack_plant_parts": {"pack_palette", "pack_canvas", "pack_machines"}, "pack_plant_plate": {"pack_palette", "pack_canvas"}, "pack_factory_shell": {"pack_canvas"},
    "pack_small_models": {"pack_canvas"}, "pack_signal_blocks": {"pack_canvas"},
    "pack_shell_blocks": {"pack_factory_shell", "pack_plant_parts", "pack_plant_plate", "pack_door_blocks", "pack_furniture_blocks", "pack_puzzle_blocks", "pack_utility_blocks", "pack_camera_blocks", "pack_command_blocks", "pack_vehicle_blocks", "pack_expedition_blocks", "pack_rack"}, "pack_vehicle_blocks": {"pack_palette", "pack_canvas"}, "pack_rack": {"pack_palette", "pack_canvas", "pack_iso"}, "pack_expedition_blocks": {"pack_palette", "pack_canvas"}, "pack_door_blocks": set(), "pack_furniture_blocks": set(), "pack_puzzle_blocks": set(), "pack_utility_blocks": set(), "pack_camera_blocks": {"pack_palette", "pack_canvas"}, "pack_command_blocks": {"pack_palette", "pack_canvas"},
    "pack_manifest": {"pack_voyage", "pack_conveyor", "pack_tech_blocks", "pack_wild_plants", "pack_fixture_blocks", "pack_building_blocks", "pack_groves", "pack_chests", "pack_props", "pack_campfire", "pack_casting", "pack_foliage", "pack_grass", "pack_petals", "pack_steam", "pack_steam_parts", "pack_palette", "pack_shell_blocks", "pack_gui", "pack_templates", "pack_tubes", "pack_parts", "pack_tags",
                      "pack_vault", "pack_vault_ae", "pack_decor_blocks", "pack_fluid_fields", "pack_world", "pack_biomes", "pack_ruins", "pack_frontier", "pack_fluids", "pack_small_models", "pack_signal_blocks"},
    "gen_default_pack": {"pack_block_rigs", "pack_vehicle_kits", "pack_villager", "pack_lantern", "pack_surfaces", "pack_voyage", "pack_item_looks", "pack_rack", "pack_expedition_blocks", "pack_foliage", "pack_grass", "pack_petals", "pack_biomes", "pack_camera_blocks", "pack_campfire", "pack_casting", "pack_command_blocks", "pack_vehicle_blocks", "pack_icons_index", "pack_palette", "pack_compose", "pack_extra", "pack_font", "pack_gui", "pack_items",
                         "pack_factory_shell", "pack_tech_blocks", "pack_wild_plants", "pack_fittings", "pack_icon_kit", "pack_vault_native", "pack_icons_native", "pack_fluid_fields", "pack_plants", "pack_terrain_hd", "pack_world_hd", "pack_site_hd", "pack_specialty", "pack_frontier_hd", "pack_machines", "pack_machines_heavy", "pack_manifest", "pack_plant_parts", "pack_plant_plate", "pack_fluids", "pack_building_blocks", "pack_groves", "pack_chests", "pack_props", "pack_fallback", "pack_block_icons", "pack_templates", "pack_terrain",
                         "pack_vault", "pack_vault_icons", "pack_food", "pack_mobs", "pack_steam", "pack_small_models", "pack_signal_blocks"},
    "check_pack": set(),
    "pack_surface_kinds": {"pack_palette"}, "pack_tech_surfaces": {"pack_glyphs", "pack_palette"},
    "pack_surface_ground": {"pack_palette", "pack_surface_kinds"}, "pack_surface_rules": {"pack_surface_ground", "pack_surface_kinds", "pack_tech_surfaces"}, "pack_surfaces": {"pack_palette", "pack_surface_rules", "pack_tech_blocks"},
    "pack_item_rules": set(), "pack_item_forms": {"pack_palette"}, "pack_item_forms_soft": {"pack_item_forms", "pack_palette"},
    "pack_item_looks": {"pack_canvas", "pack_compose", "pack_food", "pack_glyphs", "pack_icon_kit", "pack_item_forms", "pack_item_forms_soft", "pack_item_rules", "pack_palette"},
    "pack_modern": {"pack_palette"}, "gen_modern_pack": {"pack_petals", "pack_surfaces", "pack_modern", "pack_foliage", "pack_palette"},
}
for user in ("pack_manifest", "gen_default_pack"):
    ALLOWED[user].add("pack_charge")


class BoundaryTests(unittest.TestCase):
    def test_modules_only_import_what_the_layer_table_allows(self):
        import re
        tools = ROOT / "tools"
        names = {p.stem for p in tools.glob("pack_*.py")} | {"gen_default_pack", "gen_modern_pack", "check_pack"}
        self.assertEqual(names, set(ALLOWED))
        for name in names:
            text = (tools / (name + ".py")).read_text(encoding="utf-8")
            used = {m for m in re.findall(r"^\s*(?:from|import)\s+(pack_\w+)", text, re.M)}
            self.assertLessEqual(used, ALLOWED[name], name)
