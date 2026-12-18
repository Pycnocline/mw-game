import hashlib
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


def digest(root):
    return {str(p.relative_to(root)): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in sorted(root.rglob("*")) if p.is_file()}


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
                 "leaves", "bedrock", "panel", "glass", "torch", "furnace", "workbench", "chest",
                 "generator", "press", "assembler", "warehouse", "cable", "pipe",
                 "wire", "fluid_pipe", "specialty_red_crystal", "specialty_resin_vine", "specialty_frost_moss"]
        names += ["ore_" + n for n in ("iron", "copper", "coal", "tin", "zinc", "nickel", "sulfur", "quartz")]
        names += [f"ore_root_{i}" for i in range(5)]
        self.assertEqual([n for n in names if "base:" + n not in blocks], [])
        items = ROOT / "crates" / "mw-items" / "data" / "items.json"
        for key in ("fiber", "strap", "bulk_core", "pouch", "leather_pack", "frame_pack", "assembler",
                    "warehouse", "cable", "pipe", "plate", "grass"):
            self.assertTrue((COMMITTED / "textures" / "item" / (key + ".png")).is_file(), key)
        if items.is_file():
            for item in json.loads(items.read_text())["items"]:
                icon = COMMITTED / "textures" / "item" / (item["key"] + ".png")
                self.assertTrue(icon.is_file(), item["key"])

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
        self.assertEqual(pack_compose.bake(COMMITTED, self.tmp / "baked"), 6 * 10 + 8)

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
