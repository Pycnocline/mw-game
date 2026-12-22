"""数值与文件协议测试。小数组只在测试期间存在。"""

from contextlib import redirect_stdout
import io
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

import numpy as np

from dataset import Inputs, VISTAS, clips
from evaluate import evaluate, metrics
from network import Model
from temporal import render, samples
from train import train


def _frame():
    info = dict(index=0, near=0.1, far=100, exposure=1, reset=False, jitter=[0, 0],
                reprojection=np.eye(4).ravel().tolist())
    rgb = np.broadcast_to(np.array([0, 1, 0, 1], np.float32)[None, :, None], (2, 4, 3))
    return Inputs([4, 2], info, rgb, np.zeros((2, 4), np.float32),
                  np.zeros((2, 4, 2), np.float32), np.zeros((2, 4), np.float32))


class Alignment(unittest.TestCase):
    """用明确的像素对应检查坐标、深度、重置及可见性。"""

    def test_positive_jitter_shifts_only_low_resolution(self):
        frame = _frame()
        frame.info["jitter"] = [0.25, 0]
        history = (_frame(), _frame().rgb)
        _, colors, weights = samples(frame, history, np.array([0]))
        np.testing.assert_allclose(colors[0, :, 0], [0, 0.25, 0])
        self.assertGreater(weights[0, 2], 0)

    def test_motion_points_to_previous_and_checks_depth_there(self):
        frame, before = _frame(), _frame()
        frame.motion[..., 0] = 0.25
        indices = np.array([0, 1, 3])
        before.depth[0, 2] = 0.99
        _, colors, weights = samples(frame, (before, before.rgb), indices)
        self.assertEqual(colors[0, 2, 0], 1)
        np.testing.assert_allclose(weights[:, 2], [1.4, 0, 0])

    def test_depth_uses_previous_jitter_and_reprojection(self):
        frame, before = _frame(), _frame()
        frame.info["jitter"] = [-0.4, 0]
        before.info["jitter"] = [0.4, 0]
        before.depth[0, 1] = 0.5
        frame.info["reprojection"][15] = 2
        _, _, weights = samples(frame, (before, before.rgb), np.array([0, 1]))
        np.testing.assert_allclose(weights[:, 2], [1.4, 0])

    def test_no_history_leak_from_fully_reactive_or_reset(self):
        frame = _frame()
        model = Model(np.random.default_rng(2))
        for frame.info["reset"], reactive in [(True, 0), (False, 1)]:
            frame.reactive.fill(reactive)
            previous = (_frame(), 1 - frame.rgb)
            np.testing.assert_array_equal(render(model, frame, previous), render(model, frame, None))

    def test_exposure_conversion(self):
        frame, before = _frame(), _frame()
        frame.info["exposure"] = 2
        history = before, np.full_like(before.rgb, 0.5 ** (1 / 2.2))
        _, colors, _ = samples(frame, history, np.array([0]))
        self.assertAlmostEqual(float(colors[0, 2, 0]), (2 / 3) ** (1 / 2.2), places=6)


class Numerics(unittest.TestCase):
    """用差分独立核对反传及已知误差。"""

    def test_gradient(self):
        rng = np.random.default_rng(2301)
        model = Model(rng)
        model.params = [p.astype(np.float64) for p in model.params]
        batch = (rng.random((10, 9)), rng.random((10, 3, 3)), rng.random((10, 3)))
        batch[-1][::2, -1] = 0
        target = rng.random((10, 3))
        _, gradients = model.gradients(*batch, target)

        def loss():
            return np.mean((model.predict(*batch) - target) ** 2)

        for param, gradient in zip(model.params, gradients):
            for i in range(param.size):
                param.flat[i] += 1e-5
                high = loss()
                param.flat[i] -= 2e-5
                low = loss()
                param.flat[i] += 1e-5
                self.assertAlmostEqual((high - low) / 2e-5, gradient.flat[i], places=7)

    def test_metrics_compare_temporal_change_against_reference(self):
        black = np.zeros((3, 4, 3))
        first, residual = metrics(black, black, None)
        self.assertIsNone(first["temporal_mae"])
        self.assertEqual(first["ssim"], 1)
        second, _ = metrics(black + 0.3, black + 0.2, residual)
        self.assertAlmostEqual(second["psnr_db"], 20)
        self.assertAlmostEqual(second["temporal_mae"], 0.1)
        self.assertAlmostEqual(second["ssim"], (0.12 + 0.0001) / (0.13 + 0.0001))


class Files(unittest.TestCase):
    """测试拆分隔离、可重复拟合及不完整评测。"""

    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.weights = self.root / "weights.npz"

    def _fixture(self, split, scene="meadow", path="walk", length=2):
        seed = {"train": 3, "validation": (1 << 63) + 3, "vista": 1}[split]
        folder = self.root / split / scene / f"{seed}-{path}"
        folder.mkdir(parents=True)
        meta = dict(version=1, engine="test", split=split, seed=seed, scene=scene, path=path,
                    dirty=False, reference_spp=4, device={"name": "test"},
                    render=[4, 2], display=[8, 4], linear=True, frames=[])
        frame = _frame()
        for i in range(length):
            left = length - 1 - i
            eye = [left if path == "walk" else 0, 1, 2]
            seconds = -(left + (65 if path == "walk" else 0)) / 60
            meta["frames"].append(dict(frame.info, index=i, reset=i == 0, seconds=seconds,
                                       eye=eye, forward=[0, 0, 1], up=[0, 1, 0]))
            p = folder / f"{i:04d}"
            p.mkdir()
            rgba = np.repeat(frame.rgb[..., :1], 4, axis=2)
            rgba.astype("<f2").tofile(p / "color.rgba16f")
            frame.depth.astype("<f4").tofile(p / "depth.f32")
            frame.motion.astype("<f2").tofile(p / "motion.rg16f")
            frame.reactive.astype("u1").tofile(p / "reactive.r8")
            np.ones((4, 8, 3), "<f4").tofile(p / "reference.rgb32f")
            if split != "train":
                for method in ["own", "general"]:
                    np.ones((4, 8, 4), "<f2").tofile(p / f"{method}.rgba16f")
        file = folder / "manifest.json"
        file.write_text(json.dumps(meta))
        return file

    def test_bad_split_and_size(self):
        file = self._fixture("train")
        meta = json.loads(file.read_text())
        for invalid in [dict(seed=1 << 63), dict(scene=VISTAS[0]), dict(seed=2),
                        dict(split="validation", seed=1 << 63), dict(linear=False)]:
            file.write_text(json.dumps(meta | invalid))
            with self.assertRaisesRegex(ValueError, "清单错误"):
                clips(self.root, "train")
        file.write_text(json.dumps(meta))
        (file.parent / "0001" / "depth.f32").write_bytes(b"")
        with self.assertRaisesRegex(ValueError, "长度"):
            clips(self.root, "train")[0].inputs(1)

    def test_separate_training_and_incomplete_comparison(self):
        self._fixture("train")
        validation = self._fixture("validation")
        (validation.parent / "0001" / "general.rgba16f").unlink()
        vista = self._fixture("vista", VISTAS[0], "still", length=1)
        vista.write_text("验收清单不得被训练或验证读取")
        with redirect_stdout(io.StringIO()):
            train(self.root, self.weights, epochs=2)
            other = self.root / "other.npz"
            train(self.root, other, epochs=2)
        a, config = Model.load(self.weights)
        self.assertEqual(config["sequences"], ["meadow-3-walk"])
        for pa, pb in zip(a.params, Model.load(other)[0].params):
            np.testing.assert_array_equal(pa, pb)
        images = self.root / "images"
        report = evaluate(self.root, self.weights, images=images)
        self.assertFalse(report["complete_vista_comparison"])
        self.assertEqual(len(report["unpaired_baselines"]), 1)
        self.assertIsNone(report["mean_over_available_sequences"]["all"]["general"])
        self.assertEqual(len(list(images.glob("*.png"))), 2)
        with self.assertRaises(ValueError):
            evaluate(self.root, self.weights, "train")

    def test_both_camera_paths_and_contiguous_frames_required(self):
        Model(np.random.default_rng(0)).save(self.weights, {})
        self._fixture("vista", VISTAS[0], "still", length=1)
        report = evaluate(self.root, self.weights, "vista")
        self.assertFalse(report["complete_vista_comparison"])
        self.assertEqual(len(report["missing_sequences"]), 15)
        self.assertEqual(len(report["insufficient_frames"]), 1)

    def test_vista_pose_and_sampling_clock(self):
        walk = self._fixture("vista", VISTAS[0], "walk", length=3)
        still = self._fixture("vista", VISTAS[0], "still", length=3)
        for file, index, change in [
            (walk, 0, dict(eye=[0, 1, 2])),
            (walk, 1, dict(forward=[0, 0, float("nan")])),
            (walk, 1, dict(seconds=-65 / 60)),
            (walk, 2, dict(seconds=0)),
            (still, 2, dict(seconds=-0.1)),
            (still, 1, dict(eye=[2, 1, 2])),
            (still, 0, dict(forward=[1, 0, 0])),
            (walk, 2, dict(eye=[-1, 1, 2])),
        ]:
            original = file.read_text()
            meta = json.loads(original)
            meta["frames"][index].update(change)
            file.write_text(json.dumps(meta))
            with self.subTest(index=index, change=change), self.assertRaises(ValueError):
                clips(self.root, "vista")
            file.write_text(original)

    def test_vista_pair_requires_matching_length(self):
        self._fixture("vista", VISTAS[0], "walk", length=2)
        self._fixture("vista", VISTAS[0], "still", length=3)
        with self.assertRaisesRegex(ValueError, "帧数"):
            clips(self.root, "vista")

    def test_all_vistas_still_and_walking_are_counted_once(self):
        Model(np.random.default_rng(0)).save(self.weights, {})
        for scene in VISTAS:
            for path in ("still", "walk"):
                self._fixture("vista", scene, path)
        report = evaluate(self.root, self.weights, "vista")
        self.assertTrue(report["complete_vista_comparison"])
        self.assertEqual(len(report["sequences"]), 16)
        for scores in report["mean_over_available_sequences"].values():
            self.assertEqual(scores["own"], scores["general"])
            self.assertEqual(scores["own"]["ssim"], 1)
            self.assertEqual(scores["own"]["temporal_mae"], 0)

    def test_bad_model_version_or_nonfinite_weights(self):
        with self.weights.open("wb") as out:
            np.savez(out, version=2)
        with self.assertRaises(ValueError):
            Model.load(self.weights)
        self.weights.unlink()
        model = Model(np.random.default_rng(0))
        model.params[0][0, 0] = np.inf
        model.save(self.weights, {})
        with self.assertRaises(ValueError):
            Model.load(self.weights)
