"""测试数据划分、时域反馈、静态序列采样以及模型文件。"""

import json
from tempfile import TemporaryDirectory
from pathlib import Path
import unittest

import numpy as np
import torch
from dataset import Inputs, VISTAS, clips
from evaluate import metrics
from network import Models
from still import Still
from temporal import Reconstruction
from train import sets


def _frame():
    info = dict(
        index=0,
        fovy=1.2,
        near=0.1,
        far=100,
        exposure=1,
        reset=False,
        jitter=[0, 0],
        reprojection=np.eye(4).ravel().tolist(),
    )
    rgb = np.broadcast_to(np.array([0, 1, 0, 1], np.float32)[None, :, None], (2, 4, 3))
    return Inputs(
        [8, 4],
        info,
        rgb,
        np.zeros((2, 4), np.float32),
        np.zeros((2, 4, 2), np.float32),
        np.zeros((2, 4), np.float32),
    )


class Alignment(unittest.TestCase):
    """用明确的像素对应检查坐标、深度、重置及可见性。"""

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
    """测试拆分隔离、文件格式与覆盖要求。"""

    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.weights = self.root / "weights.npz"

    def _fixture(self, split, scene="meadow", path="walk", length=2):
        seed = {"train": 3, "validation": (1 << 63) + 3, "vista": 1}[split]
        folder = self.root / split / scene / f"{seed}-{path}"
        folder.mkdir(parents=True)
        meta = dict(
            version=1,
            engine="test",
            split=split,
            seed=seed,
            scene=scene,
            path=path,
            dirty=False,
            reference_spp=4,
            device={"name": "test"},
            render=[4, 2],
            display=[8, 4],
            linear=True,
            frames=[],
        )
        frame = _frame()
        for i in range(length):
            left = length - 1 - i
            eye = [left if path == "walk" else 0, 1, 2]
            seconds = -(left + (65 if path == "walk" else 0)) / 60
            meta["frames"].append(
                dict(
                    frame.info,
                    index=i,
                    reset=i == 0,
                    seconds=seconds,
                    eye=eye,
                    forward=[0, 0, 1],
                    up=[0, 1, 0],
                )
            )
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

    def test_static_training_camera_rejects_motion(self):
        file = self._fixture("train", path="still")
        self.assertEqual(len(clips(self.root, "train")), 1)
        meta = json.loads(file.read_text())
        meta["frames"][1]["eye"][0] += 1
        file.write_text(json.dumps(meta))
        with self.assertRaisesRegex(ValueError, "静止机位发生变动"):
            clips(self.root, "train")

    def test_bad_split_and_size(self):
        file = self._fixture("train")
        meta = json.loads(file.read_text())
        for invalid in [
            dict(seed=1 << 63),
            dict(scene=VISTAS[0]),
            dict(seed=2),
            dict(split="validation", seed=1 << 63),
            dict(linear=False),
        ]:
            file.write_text(json.dumps(meta | invalid))
            with self.assertRaisesRegex(ValueError, "清单错误"):
                clips(self.root, "train")
        file.write_text(json.dumps(meta))
        (file.parent / "0001" / "depth.f32").write_bytes(b"")
        with self.assertRaisesRegex(ValueError, "长度"):
            clips(self.root, "train")[0].inputs(1)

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

    def test_training_ignores_other_splits(self):
        self._fixture("train")
        self._fixture("validation")
        self._fixture("vista", VISTAS[0])
        training = clips(self.root, "train")
        self.assertEqual(len(training), 1)
        with self.assertRaises(ValueError):
            training[0].target(0, "own")
        with self.assertRaises(ValueError):
            sets(self.root)

    def test_continuity_and_lens(self):
        p = self._fixture("validation")
        original = p.read_text()
        for patch in [dict(reset=True), dict(fovy=1.1), dict(near=0.3)]:
            meta = json.loads(original)
            meta["frames"][1].update(patch)
            p.write_text(json.dumps(meta))
            with self.assertRaises(ValueError):
                clips(self.root, "validation")

    def test_partial_validation(self):
        from evaluate import verify_groups

        self._fixture("validation")
        with self.assertRaises(ValueError):
            verify_groups(clips(self.root, "validation"), "validation")

    def test_reject_invalid_model(self):
        model = Models()
        model.save(self.weights, {})
        copy, _ = Models.load(self.weights)
        for a, b in zip(model.parameters(), copy.parameters()):
            torch.testing.assert_close(a, b, rtol=0, atol=0)
        with self.assertRaises(FileExistsError):
            model.save(self.weights, {})
        with np.load(self.weights, allow_pickle=False) as f:
            state = dict(f)
        np.savez(self.weights, **(state | dict(version=99)))
        with self.assertRaises(ValueError):
            Models.load(self.weights)
        state["gate.net.0.bias"][0] = np.nan
        np.savez(self.weights, **state)
        with self.assertRaises(ValueError):
            Models.load(self.weights)


def frame(value, position=0, reset=False, reaction=0.0, exposure=1.0):
    f = _frame()
    f.info.update(
        eye=[position, 0, 0], up=[0, 1, 0], forward=[0, 0, 1], reset=reset, exposure=exposure
    )
    f.rgb = np.full_like(f.rgb, value)
    f.reactive.fill(reaction)
    return f


class Sequences(unittest.TestCase):
    def test_history_reset_and_high_reaction(self):
        h = Still()
        h(frame(0.7, reaction=0.9))
        next_frame = frame(0.2)
        np.testing.assert_array_equal(h(next_frame), Still()(next_frame))
        h(frame(0.7))
        self.assertGreater(h(next_frame)[..., 6].mean(), 0.2)
        next_frame.info["reset"] = True
        np.testing.assert_array_equal(h(next_frame), Still()(next_frame))

    def test_switch_without_access_to_camera_labels(self):
        torch.set_num_threads(1)
        net = Models().eval()
        model = Reconstruction(net)
        for i, pose in enumerate([0, 0, 1, 2, 2, 2, 0]):
            out = model(frame(0.4, position=pose, reset=(i == 0)))
            self.assertEqual(model.fixed, i in (0, 1, 4, 5))
            self.assertEqual(model.age, [1, 2, 1, 2, 2, 3, 1][i])
            np.testing.assert_allclose(out, 0.4, atol=2e-6)
        cut = frame(0.1, position=9, reset=True)
        np.testing.assert_array_equal(model(cut), Reconstruction(net)(cut))

    def test_jitter_and_invalid_shape(self):
        f = frame(0.2)
        f.info["jitter"] = [0.4, 0]
        f.rgb[:, 1] = 0.6
        out = Still()(f)
        np.testing.assert_allclose(out[:, 1, 3:6], 0.6)
        f.display = [9, 4]
        with self.assertRaises(ValueError):
            Still()(f)

    def test_aliasing_and_rejected_inputs(self):
        sample = Still()
        f = frame(0.7)
        sample(f)
        f.info["eye"][0] = 5
        f.rgb.fill(0.2)
        np.testing.assert_array_equal(sample(f), Still()(f))
        bad = frame(-0.1)
        with self.assertRaises(ValueError):
            sample(bad)
        bad = frame(0.2)
        bad.motion, bad.reactive = bad.reactive, bad.motion
        with self.assertRaises(ValueError):
            sample(bad)
        np.testing.assert_allclose(sample(f)[..., 6:12], 0.2, atol=1e-6)

    def test_constant_radiance_across_exposure(self):
        h = Still()
        a = (0.5) ** (1 / 2.2)
        b = (2 / 3) ** (1 / 2.2)
        h(frame(a))
        np.testing.assert_allclose(h(frame(b, exposure=2))[..., 6:12], b, atol=2e-6)
