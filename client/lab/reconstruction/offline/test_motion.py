"""走动低分采样器的输入边界与像素对应。仅使用合成输入。"""

from pathlib import Path
import unittest
from unittest.mock import patch

import numpy as np

from dataset import Inputs
from motion import History


def _frame(w=6, h=4, color=0.2):
    info = dict(reset=False, exposure=1, near=0.1, far=100, jitter=[0, 0],
                reprojection=np.eye(4).ravel().tolist(), eye=[0, 0, 0],
                forward=[0, 0, 1], up=[0, 1, 0])
    return Inputs([2 * w, 2 * h], info, np.full((h, w, 3), color, np.float32),
                  np.full((h, w), 0.5, np.float32), np.zeros((h, w, 2), np.float32),
                  np.zeros((h, w), np.float32))


class InvalidInput(unittest.TestCase):
    """输入不满足内存布局或数值范围时，应在加载本机库之前失败。"""

    def test_window(self):
        for value in (0, -1, 33, True, 8.0):
            with self.subTest(value=value), self.assertRaises(ValueError):
                History(value)

    def test_arrays_and_sizes(self):
        with patch("motion._gather") as load:
            for name, value in (
                ("display", [11, 8]), ("display", [10, 8]), ("display", [0, 8]),
                ("display", [8194, 8]), ("display", [12.0, 8]),
                ("depth", np.ones((4, 6, 1))), ("depth", np.full((4, 6), 1.2)),
                ("rgb", np.full((4, 6, 3), np.nan)), ("rgb", np.zeros((4, 6, 4))),
                ("motion", np.full((4, 6, 2), np.inf)), ("motion", np.zeros((4, 6))),
                ("reactive", np.full((4, 6), -1)),
            ):
                bad = _frame()
                setattr(bad, name, value)
                with self.subTest(name=name), self.assertRaises(ValueError):
                    History()(bad)
            load.assert_not_called()

    def test_camera(self):
        with patch("motion._gather") as load:
            for key, value in (
                ("jitter", [0, 2]), ("jitter", [0, 0, 0]), ("eye", [1, 2]),
                ("reprojection", [1] * 15), ("reprojection", [np.nan] * 16),
                ("near", 0), ("far", 0.05), ("exposure", np.inf), ("exposure", 0),
                ("reset", 1),
            ):
                bad = _frame()
                bad.info[key] = value
                with self.subTest(key=key), self.assertRaises(ValueError):
                    History()(bad)
            load.assert_not_called()


@unittest.skipUnless(Path(__file__).with_name("_motion.so").is_file(), "需先编译走动采样器")
class Geometry(unittest.TestCase):
    """核对运动方向、遮挡、历史上限以及曝光转换。"""

    def test_positive_motion_samples_previous_to_the_right(self):
        old, now = _frame(), _frame()
        old.rgb[:, 3] = 1
        now.motion[..., 0] = 1 / 6
        history = History(8)
        history(old)
        result = history(now)
        self.assertEqual(result.shape, (8, 12, 24))
        self.assertEqual(result.dtype, np.float32)
        self.assertTrue(np.isfinite(result).all())
        self.assertAlmostEqual(float(result[3, 4, 14]), 1 / 1.45, places=5)
        self.assertGreater(result[3, 4, 6], result[3, 8, 6] + 0.1)
        np.testing.assert_allclose(result[:, -2:, :12], 0.2, atol=1e-6)

    def test_cut_and_resize(self):
        history = History()
        history(_frame(color=0.9))
        resized = _frame(w=4)
        with self.assertRaises(ValueError):
            history(resized)
        resized.info["reset"] = True
        np.testing.assert_array_equal(history(resized), History()(resized))

    def test_window_only_keeps_last_inputs(self):
        history = History(2)
        history(_frame(color=0.9))
        recent = _frame()
        history(recent)
        recent.rgb.fill(0.8)
        np.testing.assert_allclose(history(_frame())[..., :12], 0.2, atol=1e-6)

    def test_reactive_or_occluded(self):
        for reason in ("reactive", "occluded"):
            history = History()
            history(_frame(color=0.9))
            now = _frame()
            if reason == "reactive":
                now.reactive.fill(1)
            else:
                now.info["eye"][0] = 1
                now.depth.fill(1)
            with self.subTest(reason=reason):
                np.testing.assert_allclose(history(now)[..., :12], 0.2, atol=1e-6)

    def test_same_radiance_after_change_of_exposure(self):
        history = History()
        history(_frame(color=(1 / 2) ** (1 / 2.2)))
        now = _frame(color=(2 / 3) ** (1 / 2.2))
        now.info["exposure"] = 2
        np.testing.assert_allclose(history(now)[..., :12], now.rgb[0, 0, 0], atol=1e-6)


if __name__ == "__main__":
    unittest.main()
