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
