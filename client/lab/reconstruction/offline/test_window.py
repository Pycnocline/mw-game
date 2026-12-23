"""历史窗口、稀疏采样、机位切换和两种模型的输入边界。"""

from pathlib import Path
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np

from motion import History
from test_motion import _frame


def moving(x, **overrides):
    """位置独立于颜色，以便只改变某一帧的某个像素。"""
    frame = _frame()
    frame.info.update(eye=[x, 0, 0], fovy=1.0)
    frame.info.update(overrides)
    return frame


class InputChecks(unittest.TestCase):
    def test_switch_is_boolean(self):
        for value in (0, 1, None, "false"):
            with self.subTest(value=value), self.assertRaises(ValueError):
                History(4, sparse=value)

    def test_prime_packs_only_valid_input_and_never_runs_sampler(self):
        history = History(4, sparse=True)
        with patch("motion._gather") as sampler:
            history.prime(moving(0))
            with self.assertRaises(ValueError):
                history.prime(moving(1, exposure=0))
            sampler.assert_not_called()


@unittest.skipUnless(Path(__file__).with_name("_motion.so").is_file(), "需先编译走动采样器")
class Window(unittest.TestCase):
    def test_only_older_taps_become_sparse(self):
        def sample(sparse, column):
            first = moving(0)
            if column is not None:
                first.rgb[:, column] = 1
            history = History(3, sparse=sparse)
            history(first)
            history(moving(1))
            return history(moving(2))[3, 4]

        # 输出第 4 列的绘制坐标是 2.25，最近为第 2 列，完整足迹还覆盖第 1 列。
        flat = sample(True, None)
        np.testing.assert_array_equal(sample(True, 1), flat)
        self.assertGreater(sample(True, 2)[3], flat[3])
        self.assertGreater(sample(False, 1)[3], sample(False, None)[3])

    def test_first_two_frames_and_cut_preserve_full_sampling(self):
        dense = History(4)
        sparse = History(4, sparse=True)
        for i in range(6):
            frame = moving(i, reset=(i == 4))
            frame.rgb[:, i % 6, :] = 0.8
            frame.info["jitter"] = [0.1 * (i % 3), -0.2]
            expected, actual = dense(frame), sparse(frame)
            if i in (0, 1, 4, 5):
                np.testing.assert_allclose(actual, expected, atol=2e-6)

    def test_priming_replaces_history_without_aliasing(self):
        for sparse in (False, True):
            current = History(4, sparse=sparse)
            current(moving(-1))
            old = moving(0)
            old.rgb[:, 3] = 0.9
            original = History(4, sparse=sparse)
            original(old)
            current.prime(old)
            old.rgb.fill(0)
            for i in range(1, 5):
                np.testing.assert_array_equal(current(moving(i)), original(moving(i)))


@unittest.skipUnless(
    all(Path(__file__).with_name(so).is_file() for so in ("_motion.so", "_still.so")),
    "需先编译两种采样器",
)
class Switching(unittest.TestCase):
    def model(self, **kwargs):
        from temporal import Reconstruction

        def color(x):
            return x[:, :3]

        net = SimpleNamespace(still=color, motion=color, gate=lambda x, *_: x[..., :3])
        return Reconstruction(net, **kwargs)

    def test_default_and_short_windows_survive_switches(self):
        for model, length, sparse in ((self.model(), 16, False), (self.model(length=4, sparse=True), 4, True)):
            for i in range(19):
                model(moving(i))
            self.assertEqual(len(model.motion._frames), length)
            self.assertIs(model.motion._sparse, sparse)
            model(moving(18))
            self.assertTrue(model.fixed)
            model(moving(19))
            self.assertEqual(len(model.motion._frames), 2)
            self.assertIs(model.motion._sparse, sparse)
            model(moving(20, fovy=1.1))
            self.assertTrue(model.fixed)
            self.assertEqual(model.age, 1)

    def test_only_an_explicit_adapter_may_use_base(self):
        base = np.full((8, 12, 3), 0.75, dtype=np.float32)
        model = self.model()
        with self.assertRaises(ValueError):
            model(moving(0), base)
        self.assertIsNone(model.last)

        def prepare(frame, fields, supplied):
            self.assertIs(supplied, base)
            self.assertEqual(fields.shape, (8, 12, 24))
            return np.concatenate((supplied, fields[..., 3:]), axis=-1)

        model.net.prepare = prepare
        np.testing.assert_array_equal(model(moving(0), base), base)
        np.testing.assert_array_equal(model(moving(1), base), base)


if __name__ == "__main__":
    unittest.main()
