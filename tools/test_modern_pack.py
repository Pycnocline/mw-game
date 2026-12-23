"""The modern pack is a texture layer: reproducible, complete and with the default shapes."""
import json
import tempfile
import unittest
from pathlib import Path

try:
    import PIL  # noqa: F401
except ImportError:  # the naming job runs without the imaging library
    raise unittest.SkipTest("Pillow is not installed")

import gen_modern_pack
from check_pack import check_pack

PACK = gen_modern_pack.ROOT / "assets/packs/modern"


def files(root):
    return {p.relative_to(root).as_posix(): p.read_bytes() for p in Path(root).rglob("*") if p.is_file()}


class ModernPack(unittest.TestCase):
    def test_committed_pack_matches_the_generator(self):
        with tempfile.TemporaryDirectory() as tmp:
            gen_modern_pack.write(tmp)
            made, kept = files(tmp), files(PACK)
        self.assertEqual(sorted(kept.keys() - made.keys()), [], "files that no default texture has any more")
        self.assertEqual([name for name in kept if made[name] != kept[name]], [])

    def test_it_is_a_valid_layer_that_names_its_interface(self):
        self.assertEqual(check_pack(PACK), [])
        self.assertFalse((PACK / "blocks.json").exists())
        self.assertEqual(json.loads((PACK / "pack.json").read_text(encoding="utf-8"))["ui_theme"], "modern")

    def test_nearly_every_default_texture_is_redrawn(self):
        """A tile that is new in the default pack may wait here: until `gen_modern_pack.py` runs, the default one shows."""
        for kind in ("block", "item"):
            names = [{p.stem for p in (root / "textures" / kind).glob("*.png")} for root in (gen_modern_pack.DEFAULT, PACK)]
            waiting = {n for n in names[0] - names[1] if not gen_modern_pack.keeps_default(n)}
            self.assertLess(len(waiting), 60, f"run tools/gen_modern_pack.py, waiting: {sorted(waiting)}")


if __name__ == "__main__":
    unittest.main()
