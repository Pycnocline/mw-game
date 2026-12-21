import hashlib
import json
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
try:
    import PIL  # noqa: F401
except ImportError:  # CI images may lack Pillow; the pack tools need it.
    raise unittest.SkipTest("Pillow is not installed")
import check_pack
import gen_default_pack

ROOT = Path(__file__).resolve().parent.parent
COMMITTED = ROOT / "assets" / "packs" / "default"


# The sound files and their table come from the audio crate's own synth, not from this generator.
NOT_GENERATED = ("sounds", "sounds.txt", "lang")


def digest(root):
    return {str(p.relative_to(root)): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in sorted(root.rglob("*"))
            if p.is_file() and p.relative_to(root).parts[0] not in NOT_GENERATED}


# Allowed imports between pack tool modules: a layered graph with no cycles, so a
# module can be rewritten or reassigned without touching its neighbors.
ALLOWED = {
    "pack_palette": set(), "pack_canvas": set(), "pack_font": set(), "pack_compose": set(),
    "pack_iso": {"pack_palette"}, "pack_templates": {"pack_palette"}, "pack_gui": {"pack_palette"},
    "pack_terrain": {"pack_palette"}, "pack_machines": {"pack_palette", "pack_surface"},
    "pack_surface": {"pack_palette", "pack_canvas"},
    "pack_tubes": {"pack_palette", "pack_canvas"},
    "pack_icons_survival": {"pack_palette", "pack_iso"},
    "pack_icons_tier1": {"pack_palette", "pack_iso"},
    "pack_buckets": {"pack_palette"},
    "pack_machines_heavy": {"pack_palette", "pack_machines"},
    "pack_world": {"pack_palette"},
    "pack_fluids": {"pack_palette"},
    "pack_ruins": {"pack_palette"},
    "pack_frontier": {"pack_palette"},
    "pack_fallback": {"pack_palette", "pack_compose", "pack_iso"},
    "pack_block_icons": {"pack_palette", "pack_iso"},
    "pack_crate": {"pack_palette", "pack_canvas"},
    "pack_fluid_fields": {"pack_palette"},
    "pack_items": {"pack_palette", "pack_iso", "pack_icons_survival", "pack_icons_tier1", "pack_solar", "pack_buckets",
                  "pack_fluid_fields"},
    "pack_solar": {"pack_palette", "pack_canvas"},
    "pack_extra": {"pack_palette", "pack_terrain", "pack_machines", "pack_tubes", "pack_tags", "pack_decor", "pack_strata", "pack_solar", "pack_parts", "pack_fluid_fields", "pack_world", "pack_ruins", "pack_frontier", "pack_fluids"},
    "pack_vault": {"pack_palette"}, "pack_vault_icons": {"pack_palette", "pack_iso", "pack_vault"},
    "pack_icons_index": set(),
    "pack_parts": set(), "pack_tags": {"pack_palette", "pack_canvas", "pack_tag_icons"},
    "pack_tag_icons": {"pack_palette", "pack_canvas"},
    "pack_decor": {"pack_palette"}, "pack_strata": {"pack_palette", "pack_terrain"}, "pack_decor_blocks": set(),
    "pack_plant_parts": {"pack_palette", "pack_canvas", "pack_machines"},
    "pack_shell_blocks": {"pack_plant_parts"},
    "pack_manifest": {"pack_palette", "pack_shell_blocks", "pack_gui", "pack_templates", "pack_tubes", "pack_parts", "pack_tags",
                      "pack_vault", "pack_decor_blocks", "pack_fluid_fields", "pack_world", "pack_ruins", "pack_frontier", "pack_fluids"},
    "gen_default_pack": {"pack_icons_index", "pack_palette", "pack_compose", "pack_extra", "pack_font", "pack_gui", "pack_items",
                         "pack_machines", "pack_machines_heavy", "pack_manifest", "pack_plant_parts", "pack_fluids", "pack_crate", "pack_fallback", "pack_block_icons", "pack_templates", "pack_terrain",
                         "pack_vault", "pack_vault_icons"},
    "check_pack": set(),
}


class BoundaryTests(unittest.TestCase):
    def test_modules_only_import_what_the_layer_table_allows(self):
        import re
        tools = ROOT / "tools"
        names = {p.stem for p in tools.glob("pack_*.py")} | {"gen_default_pack", "check_pack"}
        self.assertEqual(names, set(ALLOWED))
        for name in names:
            text = (tools / (name + ".py")).read_text(encoding="utf-8")
            used = {m for m in re.findall(r"^\s*(?:from|import)\s+(pack_\w+)", text, re.M)}
            self.assertLessEqual(used, ALLOWED[name], name)


class PackTests(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def test_generation_is_deterministic_and_matches_committed(self):
        gen_default_pack.generate(self.tmp / "a")
        gen_default_pack.generate(self.tmp / "b")
        self.assertEqual(digest(self.tmp / "a"), digest(self.tmp / "b"))
        self.assertEqual(digest(self.tmp / "a"), digest(COMMITTED))

    def test_default_pack_is_valid(self):
        self.assertEqual(check_pack.check_pack(COMMITTED), [])

    def test_unknown_feature_is_reported(self):
        errors = []
        block = {"model": "faces", "faces": {"all": "stone"}, "feature": "factroy"}
        check_pack.check_block(COMMITTED, "base:example", block, 16, errors)
        self.assertTrue(any("base:example" in e and "feature" in e for e in errors))

    def test_gui_and_font_are_present_and_checked(self):
        self.assertTrue((COMMITTED / "gui.json").is_file())
        self.assertTrue((COMMITTED / "font" / "default.png").is_file())
        gen_default_pack.generate(self.tmp / "g")
        (self.tmp / "g" / "textures" / "gui" / "panel.png").unlink()
        errors = check_pack.check_pack(self.tmp / "g")
        self.assertTrue(any("gui/panel" in e for e in errors))

    def test_font_has_every_printable_ascii_glyph(self):
        import pack_font
        self.assertEqual([chr(c) for c in range(33, 127) if chr(c) not in pack_font.glyphs()], [])

    def test_covers_registered_blocks_and_all_item_keys(self):
        import json
        blocks = json.loads((COMMITTED / "blocks.json").read_text())["blocks"]
        names = ["stone", "dirt", "grass", "sand", "red_sand", "gravel", "water", "snow", "log",
                 "leaves", "bedrock", "panel", "glass", "torch_floor", "furnace", "workbench", "chest",
                 "generator", "press", "assembler", "warehouse", "cable", "pipe",
                 "wire", "fluid_pipe", "specialty_red_crystal", "specialty_resin_vine", "specialty_frost_moss"]
        names += ["ore_" + n for n in ("iron", "copper", "coal", "tin", "zinc", "nickel", "sulfur", "quartz")]
        names += [f"ore_root_{i}" for i in range(5)]
        self.assertEqual([n for n in names if "base:" + n not in blocks], [])
        for key in ("fiber", "strap", "bulk_core", "pouch", "leather_pack", "frame_pack", "assembler",
                    "warehouse", "cable", "pipe", "plate", "grass"):
            self.assertTrue((COMMITTED / "textures" / "item" / (key + ".png")).is_file(), key)
        for owner, filename in (("sandbox", "items"), ("content", "region_items"),
                                ("machine", "items"), ("vault", "vault_items")):
            path = ROOT / "crates" / f"mw-{owner}" / "data" / f"{filename}.json"
            for item in json.loads(path.read_text(encoding="utf-8"))["items"]:
                icon = COMMITTED / "textures" / "item" / (item.get("icon", item["key"]) + ".png")
                self.assertTrue(icon.is_file(), item["key"])

    def test_kiln_and_processing_items_resolve_to_block_models_and_indexed_icons(self):
        blocks = json.loads((COMMITTED / "blocks.json").read_text())["blocks"]
        index = json.loads((COMMITTED / "models" / "icons.json").read_text())["icons"]
        textures = {entry["key"]: entry["texture"] for entry in index}
        for name in ("kiln_ctrl", "kiln_port", "kiln_brick", "cooling_rack",
                     "smelting_furnace_t1", "water_pump_t1"):
            self.assertIn("base:" + name, blocks)
            self.assertEqual(textures["base:" + name], "item/" + name)
        for name, source in gen_default_pack.ICON_SOURCES.items():
            self.assertIn("base:" + name, blocks)
            dest = textures["base:" + name]
            self.assertEqual((COMMITTED / "textures" / (dest + ".png")).read_bytes(),
                             (COMMITTED / "textures" / (source + ".png")).read_bytes())

    def test_conduit_part_textures_are_fully_opaque(self):
        """Thin 3D boxes must not sample transparent pixels, or the mesh looks hollow."""
        from PIL import Image

        blocks = json.loads((COMMITTED / "blocks.json").read_text(encoding="utf-8"))["blocks"]
        checked = 0
        for key, block in blocks.items():
            params = block.get("parts", {}).get("params", {})
            if not str(block.get("parts", {}).get("template", "")).startswith("conduit_"):
                continue
            for slot in ("rail", "core", "glow", "ring"):
                with Image.open(COMMITTED / "textures" / "block" / (params[slot] + ".png")) as raw:
                    img = raw.convert("RGBA")
                self.assertEqual(img.getchannel("A").getextrema()[0], 255, f"{key} {slot}")
                checked += 1
        self.assertGreater(checked, 100)

    def test_fallback_icons_fill_gaps_only_and_are_deterministic(self):
        import pack_fallback
        items = [{"key": k, "category": c, "color": 0x5aa8ee}
                 for k, c in (("x_mat", "material"), ("x_tool", "tool"), ("x_dev", "device"), ("x_blk", "block"), ("drawn", "tool"))]
        a = pack_fallback.fallback_icons(items, {"drawn"})
        b = pack_fallback.fallback_icons(items, {"drawn"})
        self.assertEqual(sorted(a), ["x_blk", "x_dev", "x_mat", "x_tool"])
        for key in a:
            self.assertEqual(a[key].size, (16, 16))
            self.assertEqual(a[key].tobytes(), b[key].tobytes())
            self.assertGreater(sum(1 for px in a[key].getdata() if px[3]), 20, key)

    def test_water_is_really_translucent(self):
        from PIL import Image
        with Image.open(COMMITTED / "textures" / "block" / "water.png") as raw:
            img = raw.convert("RGBA")
        low, high = img.getchannel("A").getextrema()
        self.assertGreaterEqual(low, 140)
        self.assertLessEqual(high, 185)

    def test_lava_is_opaque_four_frame_strip(self):
        from PIL import Image
        with Image.open(COMMITTED / "textures" / "block" / "lava.png") as raw:
            img = raw.convert("RGBA")
        self.assertEqual(img.size[1], img.size[0] * 4)
        self.assertEqual(img.getchannel("A").getextrema(), (255, 255))
        anim = json.loads((COMMITTED / "textures" / "block" / "lava.anim.json").read_text())
        self.assertEqual(anim["frames"], 4)

    def test_parts_templates_expand_within_limits_and_tiers_differ(self):
        blocks = json.loads((COMMITTED / "blocks.json").read_text(encoding="utf-8"))["blocks"]
        tpls = json.loads((COMMITTED / "models" / "templates.json").read_text(encoding="utf-8"))["templates"]
        tubes = [k for k in blocks if k.split(":")[1].split("_t")[0] in ("cable", "pipe", "fluid_pipe") and "_t" in k]
        self.assertEqual(len(tubes), 24)
        sizes = set()
        for k in tubes:
            errors = []
            out = check_pack.expand(k, blocks[k]["parts"], tpls, errors)
            self.assertEqual(errors, [], k)
            sizes.add(len(out["arm"]))
        self.assertEqual(sizes, {6, 7, 8})  # collar count grows with the tier
        a0 = check_pack.expand("a", blocks["base:cable_t0"]["parts"], tpls, [])["arm"][0]
        a7 = check_pack.expand("b", blocks["base:cable_t7"]["parts"], tpls, [])["arm"][0]
        self.assertEqual(a0["to"][1] - a0["from"][1], 1.0)  # rail thickness by tier
        self.assertEqual(a7["to"][1] - a7["from"][1], 2.0)
        for m in ("generator", "press", "assembler", "warehouse", "crusher", "battery"):
            self.assertLessEqual(len(check_pack.expand(m, blocks["base:" + m]["parts"], tpls, [])["boxes"]), 32)

    def test_parts_validation_rejects_bad_geometry_and_params(self):
        tpls = {"t": {"params": ["x"], "boxes": [
            {"from": [0, 0, 0], "to": [{"param": "x", "add": 9}, 4, 4], "faces": {"all": "stone"}}]}}
        for parts, text in (({"template": "t", "params": {"x": 8}}, "outside"),
                            ({"template": "t", "params": {}}, "params must be"),
                            ({"template": "nope", "params": {}}, "unknown parts template"),
                            ({"boxes": [{"from": [0, 0, 0], "to": [4.25, 4, 4], "faces": {"all": "stone"}}]}, "multiples of 0.5")):
            errors = []
            check_pack.check_parts(COMMITTED, "base:x", parts, 16, errors, tpls)
            self.assertTrue(any(text in e for e in errors), (parts, errors))

    def test_decor_blocks_have_textures_and_valid_models(self):
        blocks = json.loads((COMMITTED / "blocks.json").read_text(encoding="utf-8"))["blocks"]
        for name in ("tall_grass", "bloom_gold", "reed", "cactus", "dry_bush", "ice", "clay", "deep_stone",
                     "glow_fern", "spore_bulb", "fern", "shroom_red", "cactus_flower"):
            self.assertIn("base:" + name, blocks)
        for name in ("limestone", "sandstone", "permafrost", "silt", "moss_stone"):
            self.assertEqual(blocks["base:" + name], {"model": "faces", "faces": {"all": name}})
        self.assertEqual(blocks["base:ice"]["render"], "translucent")
        self.assertEqual(blocks["base:glow_fern"]["light"], {"level": 5, "color": "#66ffcc"})
        self.assertEqual(blocks["base:cactus"]["faces"]["up"], "cactus_top")
    def test_tags_palette_and_overlay_are_valid(self):
        tags = json.loads((COMMITTED / "models" / "tags.json").read_text(encoding="utf-8"))
        self.assertEqual(len(tags["icons"]), 32)
        self.assertEqual(len(tags["colors"]), 16)
        self.assertEqual({t["id"] for t in tags["presets"]}, set(range(1, 65)))  # 0 means untagged
        self.assertEqual(len({(t["color"], t["icon"]) for t in tags["presets"]}), 64)
        blocks = json.loads((COMMITTED / "blocks.json").read_text(encoding="utf-8"))["blocks"]
        tpls = json.loads((COMMITTED / "models" / "templates.json").read_text(encoding="utf-8"))["templates"]
        for k, spec in blocks.items():
            self.assertEqual("tag_overlay" in spec, k.split(":")[1].split("_t")[0] in ("cable", "pipe", "pipe_sealed", "pipe_wide", "pipe_wide_sealed", "fluid_pipe", "wire"), k)
        errors = []
        check_pack.check_parts(COMMITTED, "base:x", blocks["base:cable_t0"]["tag_overlay"], 16, errors, tpls)
        self.assertTrue(any("reserved" in e for e in errors))  # not valid as plain parts

    def test_ramp_derivation_matches_hand_computed_values(self):
        import pack_compose
        ramp = pack_compose.derive_ramp("#808080")
        self.assertEqual(ramp[2], (128, 128, 128, 255))
        self.assertEqual(ramp[3][:3], (166, 159, 144))  # 30% toward #ffe6b4, rounded half up
        self.assertEqual(ramp[0][:3], (47, 50, 57))  # 72% toward #10141e, hand-computed: (128*28+16*72+50)//100 = 47
        self.assertTrue(all(ramp[i][0] <= ramp[i + 1][0] for i in range(4)))

    def test_composition_is_deterministic_and_bakes_every_family(self):
        import pack_compose
        a = pack_compose.compose(COMMITTED, "ingot", "copper")
        b = pack_compose.compose(COMMITTED, "ingot", "copper")
        self.assertEqual(a.tobytes(), b.tobytes())
        self.assertNotEqual(a.tobytes(), pack_compose.compose(COMMITTED, "ingot", "tin").tobytes())
        self.assertEqual(pack_compose.bake(COMMITTED, self.tmp / "baked"), 7 * 10 + 8)

    def test_other_sizes_are_valid_native_where_drawn_and_deterministic(self):
        import pack_compose
        from PIL import Image
        for size in (32, 64):
            gen_default_pack.generate(self.tmp / f"s{size}", size)
            gen_default_pack.generate(self.tmp / f"t{size}", size)
            self.assertEqual(check_pack.check_pack(self.tmp / f"s{size}"), [])
            self.assertEqual(digest(self.tmp / f"s{size}"), digest(self.tmp / f"t{size}"))
            tile = self.tmp / f"s{size}" / "textures" / "block"
            with Image.open(tile / "generator_front.png") as im:
                self.assertEqual(im.size, (size, size))
            with Image.open(tile / "cable_t7_arm.png") as im:
                self.assertEqual(im.size, (size, size))
            self.assertEqual(pack_compose.compose(self.tmp / f"s{size}", "ingot", "iron").size, (size, size))

    def test_high_detail_is_smoother_than_an_enlarged_16_tile(self):
        from PIL import Image
        gen_default_pack.generate(self.tmp / "d", 32)
        with Image.open(self.tmp / "d" / "textures" / "block" / "press_front.png") as raw:
            native = raw.convert("RGBA")
        with Image.open(COMMITTED / "textures" / "block" / "press_front.png") as raw:
            enlarged = raw.convert("RGBA").resize((32, 32), Image.NEAREST)
        self.assertNotEqual(native.tobytes(), enlarged.tobytes())
        self.assertGreater(len(set(native.getdata())), len(set(enlarged.getdata())))

    def test_checker_reports_missing_texture_and_bad_tile(self):
        gen_default_pack.generate(self.tmp / "p")
        (self.tmp / "p" / "textures" / "block" / "stone.png").unlink()
        errors = check_pack.check_pack(self.tmp / "p")
        self.assertTrue(any("missing texture block/stone" in e for e in errors))
        (self.tmp / "p" / "pack.json").write_text(
            '{"format_version":1,"id":"x","name":"x","version":"1","tile_size":17}')
        self.assertTrue(any("tile_size" in e for e in check_pack.check_pack(self.tmp / "p")))


if __name__ == "__main__":
    unittest.main()
