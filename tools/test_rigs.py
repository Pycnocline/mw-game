"""Checks of the sample machine rigs: closed loops, known tiles, parts inside their cells."""
import json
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


def looks_same_after(solids, axis, pivot, deg):
    """Whether turning the solids about the axis by `deg` gives the same picture: every solid is
    either a drum around the axis or one of a ring of equal ones."""
    if deg % 360 == 0:
        return True
    rings, across = {}, [k for k in range(3) if k != "xyz".index(axis)]
    for solid in solids:
        turn = solid.get("turn")
        if turn and turn["axis"] == axis and [turn["pivot"][k] for k in across] == [pivot[k] for k in across]:
            shape = json.dumps({**solid, "turn": None}, sort_keys=True)
            rings.setdefault(shape, set()).add(round(turn["deg"] % 360, 3))
        elif "drum" not in solid or solid["drum"]["axis"] != axis or [solid["drum"]["at"][k] for k in across] != [pivot[k] for k in across]:
            return False
    return all({round((d + deg) % 360, 3) for d in ring} == ring for ring in rings.values())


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
        """A swing ends where it began, or a whole number of equal parts further on."""
        for name, rig in self.rigs.items():
            for group in rig["groups"]:
                for op in group.get("ops", []):
                    swing = op.get("swing")
                    if swing and swing["curve"]["period"] >= 2 and "ore" not in str(group["solids"]):
                        keys = swing["curve"]["keys"]
                        off = round(keys[-1][1] - keys[0][1], 5)
                        self.assertTrue(looks_same_after(group["solids"], swing["axis"], swing["pivot"], off), f"{name}: {off}")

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
