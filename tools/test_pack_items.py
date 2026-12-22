"""Icons by table: every item has a rule, families are told apart, dropped items show a known icon."""
import json
import re
import unittest
from pathlib import Path

try:
    from PIL import Image
except ImportError:  # the naming job runs without the imaging library
    raise unittest.SkipTest("Pillow is not installed")

from gen_default_pack import MORE_ITEMS, shard_item_keys
from pack_glyphs import SIGNS
from pack_item_looks import RULES, WORD_SIGNS, look_of, table_icons

PACK = Path(__file__).resolve().parent.parent / "assets/packs/default"


class ItemLooks(unittest.TestCase):
    def test_every_content_item_has_an_icon_file(self):
        bare = [k for k in {*shard_item_keys(), *MORE_ITEMS} if not (PACK / "textures/item" / (k + ".png")).is_file()]
        self.assertEqual(bare, [])

    def test_an_item_without_a_rule_is_an_error_naming_it(self):
        with self.assertRaisesRegex(ValueError, "never_heard_of_it"):
            table_icons(["never_heard_of_it"], 16)

    def test_material_tier_and_purpose_change_the_icon(self):
        keys = ["ingot_tin", "ingot_gold", "ingot_steel", "cell_t1", "cell_t2", "module_speed", "module_range", "blueprint_beam", "blueprint_chem"]
        self.assertEqual(len({img.tobytes() for img in table_icons(keys, 16).values()}), len(keys))
        self.assertEqual(look_of("stellar_alloy_gear")[0], "gear")

    def test_no_rule_names_a_key_that_an_earlier_rule_takes(self):
        lost = []
        for i, (pattern, *_) in enumerate(RULES):
            for name in re.split(r"\|(?![^(]*\))", pattern.pattern):
                if re.fullmatch(r"[a-z0-9_]+", name) and any(earlier.fullmatch(name) for earlier, *_ in RULES[:i]):
                    lost.append(name)
        self.assertEqual(lost, [])

    def test_signs_exist(self):
        named = {sign[0].lstrip("~") for *_, sign in ((form, color, sign) for _, form, color, *sign in RULES) if sign}
        self.assertLessEqual(named | set(WORD_SIGNS.values()), set(SIGNS))

    def test_dropped_items_point_at_shipped_icons(self):
        icons = json.loads((PACK / "models/icons.json").read_text(encoding="utf-8"))["icons"]
        missing = [i["texture"] for i in icons if not (PACK / "textures" / (i["texture"] + ".png")).is_file()]
        self.assertEqual(missing, [])

    def test_no_icon_is_a_solid_square(self):
        solid = []
        for path in PACK.parent.glob("*/textures/item/*.png"):
            if not path.name.startswith(("mob_", "player_", "creature_")):  # creature and player skins share the folder
                with Image.open(path) as img:
                    if img.convert("RGBA").getchannel("A").getextrema()[0] == 255:
                        solid.append(path.name)
        self.assertEqual(solid, [])


if __name__ == "__main__":
    unittest.main()
