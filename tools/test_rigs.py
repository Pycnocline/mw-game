"""Checks of the sample machine rigs: closed loops, known tiles, parts inside their cells."""
import unittest

try:
    import PIL  # noqa: F401
except ImportError as error:
    raise unittest.SkipTest("Pillow is not installed") from error

from gen_rigs import rigs
from pack_rig_tiles import tiles


def curves(group):
    for op in group.get("ops", []):
        for body in op.values():
            if "curve" in body:
                yield next(iter(op)), body["curve"]


class RigTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.rigs = rigs()

    def solids(self):
        for name, rig in self.rigs.items():
            for group in rig["groups"]:
                for solid in group["solids"]:
                    yield name, rig, group, solid

    def test_every_tile_exists(self):
        used = {t for *_, s in self.solids() for t in s["tex"].values()}
        self.assertEqual(used - set(tiles()), set())

    def test_key_times_rise_and_span_the_period(self):
        for name, rig in self.rigs.items():
            for group in rig["groups"]:
                for kind, curve in curves(group):
                    times = [t for t, _ in curve["keys"]]
                    self.assertEqual(times, sorted(times), f"{name} {kind}")
                    self.assertEqual(times[0], 0, f"{name} {kind}")
                    self.assertAlmostEqual(times[-1], curve["period"], msg=f"{name} {kind}")

    def test_swings_close_their_loop(self):
        for name, rig in self.rigs.items():
            for group in rig["groups"]:
                for kind, curve in curves(group):
                    if kind == "swing" and curve["period"] >= 2 and "ore" not in str(group["solids"]):
                        self.assertAlmostEqual(curve["keys"][0][1], curve["keys"][-1][1], places=5, msg=name)

    def test_boxes_have_volume(self):
        for name, _, _, solid in self.solids():
            if "box" in solid:
                b = solid["box"]
                self.assertTrue(all(b[k] < b[k + 3] for k in range(3)), f"{name}: {b}")

    def test_still_bodies_keep_to_their_footprint(self):
        """Trim may stand out by a finger's width; chimneys may rise above the top cell."""
        for name, rig, group, solid in self.solids():
            if group.get("ops") or "box" not in solid or "turn" in solid:
                continue
            b, (w, _, d) = solid["box"], rig["size"]
            for lo, hi, cells in ((b[0], b[3], w), (b[2], b[5], d)):
                self.assertGreaterEqual(lo, -1, f"{name}: {b}")
                self.assertLessEqual(hi, cells * 16 + 1, f"{name}: {b}")


if __name__ == "__main__":
    unittest.main()
