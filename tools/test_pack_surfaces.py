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
import pack_handdrawn
from pack_surfaces import SCREEN, maps
from pack_tech_blocks import surface_looks

PACKS = Path(__file__).resolve().parent.parent / "assets/packs"
BLOCKS = json.loads((PACKS / "default/blocks.json").read_text(encoding="utf-8"))["blocks"]
TILES = {name: PACKS / name / "textures/block" for name in ("default", "modern")}
CLASSIC = maps(TILES["default"], BLOCKS)  # raises when a tile has no rule
MODERN = maps(TILES["modern"], BLOCKS, TILES["default"], painted)

LOOKS = surface_looks(BLOCKS)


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
                     "plant_core_lit_top", "ruin_door_t1", "ruin_door_t2", "ruin_door_t3", "tech_stone_carved_gauge_violet", "generator_front"):
            self.assertGreater(share(CLASSIC[name], "B", 80), 0.03, name)
            self.assertGreater(share(MODERN[name], "B", 80), 0.03, name)

    def test_a_lit_panel_fades_toward_its_dark_frame(self):
        for found in (CLASSIC, MODERN):
            for name in ("vault_panel_lit_bright", "vault_panel_lit_dark", "vault_crystal_lamp", "vault_glass_lit"):
                b = found[name].getchannel("B")
                middle, near = b.getpixel((b.width // 2, b.height // 2)), b.getpixel((b.width // 16 + 1, b.height // 16 + 1))
                self.assertTrue(b.getpixel((0, 0)) == 0 < near < middle * 0.75, (name, near, middle))

    def test_every_lit_block_shows_its_light(self):
        for key, spec in BLOCKS.items():
            if key.endswith("_lit") and "light" in spec:
                faces = spec["faces"].values()
                self.assertTrue(any(share(CLASSIC[t], "B", 80) > 0.02 for t in faces), key)
                self.assertTrue(any(share(MODERN[t], "B", 80) > 0.02 for t in faces), key)

    def test_paint_metal_and_dark_lamps_do_not_glow(self):
        dark = ["lamp_off", "exp_lamp_off", "plant_core_top", "plant_core_front", "hazard", "gold_plaque", "chest_latch", "dye_yellow",
                "carpet_yellow", "steam_tank_top", "tech_hull_shell_gold", "tech_hull_shell_violet", "copper_block", "ore_gold", "safe_front"]
        for name in dark:
            self.assertEqual(share(CLASSIC[name], "B"), 0, name)
            self.assertEqual(share(MODERN[name], "B"), 0, name)

    def test_wood_and_stone_machines_are_not_metal(self):
        for name in ("tech_timber_side", "tech_stone_side", "door_oak_lower", "furnace_front", "steam_boiler_side", "ruin_door_t1"):
            self.assertEqual(share(CLASSIC[name], "G"), 0, name)
        for name in ("chest_front", "chest_side"):  # the modern chest has posts of wood where the classic one has straps
            self.assertEqual(share(MODERN[name], "G"), 0, name)

    def test_metal_is_never_nearly_black(self):
        for name, img in CLASSIC.items():
            if share(img, "G"):
                art = Image.open(TILES["default"] / (name + ".png")).convert("RGB")
                bare = [p for p, m in zip(art.get_flattened_data() if hasattr(art, "get_flattened_data") else art.getdata(), img.getchannel("G").tobytes()) if m]
                self.assertGreater(sum(max(p) for p in bare) / len(bare), 90, name)

    def test_common_blocks_have_texture_to_touch(self):
        for found in (CLASSIC, MODERN):
            for name, depth in (("deco_stone_brick", 36), ("rubble", 36), ("planks", 12), ("log_side", 8)):  # joints deep enough to cast a shadow; wood keeps to fine seams, deeper ones turn into black slots by lamplight
                self.assertLess(found[name].getchannel("A").getextrema()[0], 255 - depth, name)
            for name in ("planks", "log_side"):  # but wood does not fall apart into splinters
                self.assertGreater(found[name].getchannel("A").getextrema()[0], 255 - 60, name)
            for name in ("sand", "red_sand", "snow", "dirt", "concrete", "stone"):  # neither blank nor ledges
                self.assertTrue(5 <= 255 - found[name].getchannel("A").getextrema()[0] <= 50, name)

    def test_plain_modern_ground_is_not_a_web_of_steps(self):
        for name in ("dirt", "sand", "snow", "concrete"):
            a = MODERN[name].getchannel("A")
            size = a.width
            steps = [abs(a.getpixel((x, y)) - a.getpixel(at)) >= 5 for y in range(size) for x in range(size) for at in ((x - 1, y), (x, y - 1)) if min(at) >= 0]
            self.assertLess(sum(steps) / len(steps), 0.1, name)

    def test_joints_are_where_they_are_drawn(self):
        for found in (CLASSIC, MODERN):
            for name, level in (("ruin_brick", 225), ("ruin_brick_cracked", 225), ("chest_front", 230), ("kitchen_floor", 225)):
                sunk = 1 - share(found[name], "A", level)
                self.assertTrue(0.08 < sunk < 0.5, (name, sunk))

    def test_no_tile_sits_in_a_pit(self):
        for found in (CLASSIC, MODERN):
            for name, img in found.items():
                if name not in LOOKS:
                    self.assertEqual(img.getchannel("A").getextrema()[1], 255, name)

    def test_ore_continues_the_stone_beside_it(self):
        for found, tiles in ((CLASSIC, "default"), (MODERN, "modern")):
            stone = found["stone"].tobytes()
            for path in TILES[tiles].glob("ore_*.png"):
                if path.stem.endswith("_m") or path.stem.startswith("ore_root"):
                    continue
                art = [Image.open(TILES["default"] / (n + ".png")).convert("RGB").resize(found["stone"].size, Image.NEAREST).tobytes()
                       for n in (path.stem, "stone")]
                own = found[path.stem].tobytes()
                for i in range(len(stone) // 4):
                    if art[0][i * 3:i * 3 + 3] == art[1][i * 3:i * 3 + 3]:
                        self.assertEqual(own[i * 4:i * 4 + 4], stone[i * 4:i * 4 + 4], path.stem)

    def test_glints_differ_between_tiles_and_keep_off_the_border(self):
        for found in (CLASSIC, MODERN):
            seen = set()
            for name in ("stone", "sand", "snow", "limestone", "deep_stone"):
                r = found[name].getchannel("R")
                spots = frozenset((x, y) for x in range(r.width) for y in range(r.height) if r.getpixel((x, y)) >= 200)
                self.assertTrue(all(0 < x < r.width - 1 and 0 < y < r.height - 1 for x, y in spots), name)
                seen.add(spots)
            self.assertGreater(len(seen), 3)

    def test_mixed_tiles_have_their_materials(self):
        for found in (CLASSIC, MODERN):
            self.assertGreater(share(found["door_oak_upper"], "R", 230), 0.05)  # panes
            self.assertTrue(0.2 < share(found["sink_top"], "R", 230) < 0.6)  # water inside a rim
            self.assertLess(found["sink_top"].getchannel("A").getextrema()[0], 255)
            for name in ("door_steel_leaf", "tank_side"):  # glass in metal
                self.assertTrue(share(found[name], "R", 230) > 0.05 and share(found[name], "G") > 0.1, name)
            self.assertGreater(share(found["steam_boiler_front"], "B", 80), 0.02)  # fire in a brass case
            self.assertGreater(share(found["cable_t2_rail"], "G"), 0.1)

        self.assertTrue(0.1 < share(CLASSIC["chest_front"], "G") < 0.5)  # straps on wood

    def test_the_lantern_map_follows_its_own_cut_out(self):
        for found, tiles in ((CLASSIC, "default"), (MODERN, "modern")):
            for name in ("lantern_side", "lantern_side_hung"):
                holes = Image.open(TILES[tiles] / (name + ".png")).convert("RGBA").getchannel("A").tobytes()
                self.assertTrue(all((a > 0) == (r > 0) for a, r in zip(holes, found[name].getchannel("R").tobytes())), name)

    def test_both_packs_light_the_same_tiles(self):
        self.assertEqual(CLASSIC.keys(), MODERN.keys())
        for name in CLASSIC.keys() - pack_handdrawn.NAMES:  # 手绘原稿的灯和改画包的脚本版不是同一张画
            self.assertAlmostEqual(share(CLASSIC[name], "B"), share(MODERN[name], "B"), delta=0.12, msg=name)

    def test_only_blocks_with_screens_and_no_light_carry_emission(self):
        self.assertEqual(BLOCKS["base:vault_term_craft"].get("emission"), SCREEN)
        for key in ("base:furnace", "base:vault_lamp_lit", "base:stone"):
            self.assertNotIn("emission", BLOCKS[key])

    def test_cloth_and_sand_soak_up_rain(self):
        cloth = {k for k in BLOCKS if k.startswith(("base:carpet_", "base:cloth_"))}
        self.assertEqual(len(cloth), 16)
        soaked = {k for k, b in BLOCKS.items() if b.get("soaks")}
        beds = {f"base:{half}{facing}" for half in ("bed", "bed_head") for facing in ("", ":east", ":south", ":west")}
        self.assertEqual(soaked, cloth | beds | {"base:curtain", "base:curtain_open", "base:sand", "base:red_sand"})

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

    def test_far_grass_stays_light_at_the_tips(self):
        """Averaged down like a mip level, a sheet is still lighter near the tips than at the root."""
        for pack, tiles in TILES.items():
            for name in ("tall_sward", "tall_fresh_sward", "tall_deep_sward", "tall_straw_sward"):
                img = Image.open(tiles / f"{name}.png").convert("RGBA")
                rows = [[sum(img.getpixel((x, y))[:3]) for x in range(img.width)] for y in (img.height // 4, img.height - 1)]
                tips, root = (sum(row) / len(row) for row in rows)
                self.assertGreater(tips, root * 1.5, (pack, name))


if __name__ == "__main__":
    unittest.main()
