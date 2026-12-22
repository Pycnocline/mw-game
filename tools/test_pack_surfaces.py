"""Surface maps: every tile has a rule, lights glow and paint does not, both packs agree, and the checker rejects bad maps."""
import json
import tempfile
import unittest
from pathlib import Path

try:
    from PIL import Image
except ImportError:  # the naming job runs without the imaging library
    raise unittest.SkipTest("Pillow is not installed")

from check_pack import check_pack
from check_surfaces import check_surface_fields, check_surfaces
from gen_modern_pack import painted
from pack_surfaces import SCREEN, maps

PACKS = Path(__file__).resolve().parent.parent / "assets/packs"
BLOCKS = json.loads((PACKS / "default/blocks.json").read_text(encoding="utf-8"))["blocks"]
TILES = {name: PACKS / name / "textures/block" for name in ("default", "modern")}
CLASSIC = maps(TILES["default"], BLOCKS)  # raises when a tile has no rule
MODERN = maps(TILES["modern"], BLOCKS, TILES["default"], painted)


def share(img, channel, at_least=1):
    return sum(img.getchannel(channel).histogram()[at_least:]) / (img.width * img.height)


class Surfaces(unittest.TestCase):
    def test_channels_keep_the_format(self):
        for found in (CLASSIC, MODERN):
            for name, img in found.items():
                self.assertEqual(sum(img.getchannel("G").histogram()[1:255]), 0, name)
                self.assertGreater(img.getchannel("A").getextrema()[0], 0, name)

    def test_lights_and_screens_glow(self):
        for name in ("industrial_lamp", "lamp_red", "torch_flame", "furnace_front", "cable_t0_glow", "cable_t7_glow", "vault_term_front",
                     "plant_core_lit_top", "tech_stone_carved_gauge_violet", "generator_front"):
            self.assertGreater(share(CLASSIC[name], "B", 80), 0.03, name)
            self.assertGreater(share(MODERN[name], "B", 80), 0.03, name)

    def test_paint_metal_and_dark_lamps_do_not_glow(self):
        dark = ["lamp_off", "exp_lamp_off", "plant_core_top", "plant_core_front", "hazard", "gold_plaque", "chest_latch", "dye_yellow",
                "carpet_yellow", "steam_tank_top", "tech_hull_shell_gold", "tech_hull_shell_violet", "copper_block", "ore_gold"]
        for name in dark:
            self.assertEqual(share(CLASSIC[name], "B"), 0, name)
            self.assertEqual(share(MODERN[name], "B"), 0, name)

    def test_wood_and_stone_machines_are_not_metal(self):
        for name in ("tech_timber_side", "tech_stone_side", "chest_front", "furnace_front"):
            self.assertEqual(share(CLASSIC[name], "G"), 0, name)

    def test_metal_is_never_nearly_black(self):
        for name, img in CLASSIC.items():
            if name.startswith("tech_") and share(img, "G"):
                art = Image.open(TILES["default"] / (name + ".png")).convert("RGB")
                bare = [p for p, m in zip(art.get_flattened_data() if hasattr(art, "get_flattened_data") else art.getdata(), img.getchannel("G").tobytes()) if m]
                self.assertGreater(sum(max(p) for p in bare) / len(bare), 90, name)

    def test_both_packs_light_the_same_tiles(self):
        self.assertEqual(CLASSIC.keys(), MODERN.keys())
        for name in CLASSIC:
            self.assertAlmostEqual(share(CLASSIC[name], "B"), share(MODERN[name], "B"), delta=0.12, msg=name)

    def test_only_blocks_with_screens_and_no_light_carry_emission(self):
        self.assertEqual(BLOCKS["base:vault_term_craft"].get("emission"), SCREEN)
        for key in ("base:furnace", "base:vault_lamp_lit", "base:stone"):
            self.assertNotIn("emission", BLOCKS[key])

    def test_the_checker_rejects_bad_maps(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / "textures/block"
            folder.mkdir(parents=True)
            Image.new("RGBA", (16, 16)).save(folder / "a.png")
            Image.new("RGBA", (16, 16), (0, 90, 0, 0)).save(folder / "a_m.png")
            Image.new("RGBA", (32, 32)).save(folder / "b_m.png")
            errors = []
            check_surfaces(Path(tmp), errors)
            check_surface_fields("x", {"translucency": 2, "emission": True}, errors)
        self.assertEqual(len(errors), 5, errors)
        self.assertEqual(check_pack(PACKS / "default"), [])


if __name__ == "__main__":
    unittest.main()
