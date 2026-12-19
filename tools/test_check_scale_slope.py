import unittest
from pathlib import Path

import check_scale_slope as css


def tier(n, allocs, ns):
    return {"n": n, "allocs_per_step": allocs, "step": {"median_ns": ns}}


class SlopeTests(unittest.TestCase):
    def test_linear_has_exponent_one(self):
        self.assertAlmostEqual(css.exponent(10, 100, 100, 1000), 1.0)

    def test_quadratic_has_exponent_two(self):
        self.assertAlmostEqual(css.exponent(10, 100, 100, 10000), 2.0)

    def test_missing_values_give_none(self):
        self.assertIsNone(css.exponent(10, 0, 100, 5))
        self.assertIsNone(css.exponent(10, 5, 10, 5))

    def test_curvature_detects_bend(self):
        case = {"name": "x", "unit": "u", "tiers": [
            tier(100, 100, 1e6), tier(1000, 1000, 1e7), tier(10000, 100000, 1e9)]}
        row = css.summarize(case)
        self.assertAlmostEqual(row["allocs"]["s_low"], 1.0)
        self.assertAlmostEqual(row["allocs"]["s_high"], 2.0)
        self.assertAlmostEqual(row["allocs"]["curvature"], 1.0)

    def test_two_tiers_have_no_curvature(self):
        case = {"name": "x", "unit": "u", "tiers": [tier(1, 1, 1), tier(10, 10, 10)]}
        self.assertIsNone(css.summarize(case)["time"]["curvature"])

    def test_tiers_are_sorted_by_size(self):
        case = {"name": "x", "unit": "u", "tiers": [tier(1000, 1000, 1000), tier(10, 10, 10)]}
        self.assertAlmostEqual(css.summarize(case)["allocs"]["s_low"], 1.0)


class SharedProbeTests(unittest.TestCase):
    """三个工作区各带一份计数分配器与斜率判定，内容必须一致。"""

    ROOT = Path(__file__).resolve().parent.parent
    COPIES = (
        "apps/mw-headless/examples/scale_curve",
        "network/examples/scale_curve",
        "client/play/examples/scale_curve",
    )

    def test_copies_are_identical(self):
        for name in ("alloc.rs", "slope.rs"):
            texts = {(self.ROOT / d / name).read_text(encoding="utf-8") for d in self.COPIES}
            self.assertEqual(len(texts), 1, f"{name} 的三份副本不一致")


if __name__ == "__main__":
    unittest.main()
