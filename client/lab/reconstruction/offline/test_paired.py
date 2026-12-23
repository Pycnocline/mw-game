"""用自造像素和临时清单检查双路线的训练隔离、推理与权重校验。"""

from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import numpy as np
import torch

from dataset import Clip, shown
from paired import data, patches, train
from paired.networks import Route
from temporal import Reconstruction
from test_offline import frame


def _training(root, seed, scene="meadow", index=0):
    """为一段采集构造清单。测试不读取任何实际训练或验收场景。"""
    flag = "--stress" if seed in (5303, 5314, 5315) else "--motion"
    extra = 5312 <= seed <= 5315
    command = ["capture", "out", "train", "all", str(seed), "464x256", "32", "4", flag, "--paired"]
    if extra:
        command.append("--extra")
    return Clip(
        root,
        dict(
            scene=scene,
            seed=seed + (index << 61),
            split="train",
            paired=True,
            extra=extra,
            command=command,
            display=[464, 256],
            frames=[{}] * 32,
            reference_spp=4,
            path="still" if seed % 4 == 0 else "walk",
            dirty=False,
        ),
    )


class Isolation(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def test_detect_same_pixels_or_camera_across_sets(self):
        clip = _training(self.root, 5300)
        clip.meta["frames"] = [dict(eye=[1, 2, 3], forward=[0, 0, 1], up=[0, 1, 0])]
        folder = self.root / "0000"
        folder.mkdir()
        color, ref = folder / "color.rgba16f", folder / "reference.rgb32f"
        color.write_bytes(b"input")
        ref.write_bytes(b"target")
        original = data.fingerprints([clip])
        samples = {"confirm": [clip]}
        color.write_bytes(b"new input")
        ref.write_bytes(b"new target")
        with self.assertRaises(ValueError):
            data.audit(original, samples)
        clip.meta["frames"][0]["eye"][0] = 2
        self.assertEqual(data.audit(original, samples)["confirm"]["overlap"], [0, 0, 0])
        for path, content in ((color, b"input"), (ref, b"target")):
            saved = path.read_bytes()
            path.write_bytes(content)
            with self.assertRaises(ValueError):
                data.audit(original, samples)
            path.write_bytes(saved)

    def test_fresh_complete_training_only(self):
        for i in range(32):
            folder = self.root / f"{i:04d}"
            folder.mkdir()
            (folder / "general.rgba16f").touch()
        rows = [
            _training(self.root, n, scene, index)
            for n in (5300, 5301, 5302, 5303, 5312, 5313, 5314, 5315)
            for index, scene in enumerate(("meadow", "rain", "workshop", "turn"))
        ]
        # 仅替换清单加载，沿用真实的拆分规则和逐帧文件检查。
        with patch.object(data, "clips", return_value=rows):
            self.assertEqual(len(data.groups(self.root, "train")), 32)
            (self.root / "0000" / "own.rgba16f").touch()
            with self.assertRaises(ValueError):
                data.groups(self.root, "train")
            (self.root / "0000" / "own.rgba16f").unlink()
            (self.root / "0031" / "general.rgba16f").unlink()
            with self.assertRaises(ValueError):
                data.groups(self.root, "train")

    def test_reject_wrong_or_repeated_seed(self):
        valid = _training(self.root, 5300)
        for rows in ([_training(self.root, 5400)], [valid, valid]):
            with patch.object(data, "clips", return_value=rows), self.assertRaisesRegex(
                ValueError, "采样参数"
            ):
                data.groups(self.root, "train")
        with patch.object(data, "clips", return_value=[valid]), self.assertRaisesRegex(
            ValueError, "采集不完整"
        ):
            data.groups(self.root, "train")

    def test_validation_and_unpaired_cannot_train(self):
        for change in (dict(split="validation"), dict(split="vista"), dict(paired=False)):
            c = _training(self.root, 5300)
            c.meta.update(change)
            with self.assertRaises(ValueError):
                patches._prepare((c, self.root))
            for kind in ("a", "b"):
                with self.assertRaises(ValueError):
                    train.learn(kind, [c], True, 1, self.root)
        unpaired = _training(self.root, 5300)
        unpaired.meta["paired"] = False
        with self.assertRaises(ValueError):
            data.base_input(unpaired, 0)

    def test_equal_targets_and_separate_inputs(self):
        # 只有一对 32×32 图块。通用输入为黑，参考两帧故意不同。
        c = _training(self.root, 5300)
        c.meta.update(display=[32, 32], render=[16, 16], frames=[])
        for i in range(2):
            f = frame(0.5, reset=i == 0)
            c.meta["frames"].append(dict(f.info, index=i))
            folder = self.root / f"{i:04d}"
            folder.mkdir()
            np.full((16, 16, 4), 0.5, "<f2").tofile(folder / "color.rgba16f")
            np.zeros((16, 16), "<f4").tofile(folder / "depth.f32")
            np.zeros((16, 16, 2), "<f2").tofile(folder / "motion.rg16f")
            np.zeros((16, 16), "u1").tofile(folder / "reactive.r8")
            np.zeros((32, 32, 4), "<f2").tofile(folder / "general.rgba16f")
            np.full((32, 32, 3), i + 1, "<f4").tofile(folder / "reference.rgb32f")
        for name in ("general", "own"):
            with self.assertRaises(ValueError):
                c.target(0, name)
        for kind in ("a", "b"):
            (self.root / kind).mkdir()
        patches._prepare((c, self.root))
        a, b = [np.load(self.root / k / (c.label + ".npy"), allow_pickle=False) for k in ("a", "b")]
        self.assertEqual(a.shape, (24, 2, 32, 32, 32))
        self.assertEqual(b.shape, (24, 2, 32, 32, 27))
        np.testing.assert_array_equal(a[..., :24], b[..., :24])
        np.testing.assert_array_equal(a[..., 24:27], 0)
        np.testing.assert_array_equal(a[..., -3:], b[..., -3:])
        for i in range(2):
            expected = shown(np.float32(i + 1), 1).astype("f2")
            np.testing.assert_array_equal(b[:, i, ..., -3:], expected)

    def test_reject_bad_training_cache(self):
        c = _training(self.root, 5300)
        (self.root / "a").mkdir()
        np.save(self.root / "a" / (c.label + ".npy"), np.zeros((2, 3), "f2"))
        with self.assertRaises(ValueError):
            train.learn("a", [c], True, 1, self.root)


class Routes(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.addClassCleanup(torch.set_num_threads, torch.get_num_threads())
        torch.set_num_threads(1)
        with torch.random.fork_rng(devices=[]):
            torch.random.default_generator.manual_seed(2687)
            cls.a, cls.b = Route("a").eval(), Route("b").eval()
        cls.base = np.full((4, 8, 3), 0.4, np.float32)

    def test_prepare_route_and_depth(self):
        f = frame(0.4)
        f.info.update(jitter=[0.4, 0], near=0.125, far=8)
        f.depth[:, 1:3] = 1
        fields = np.zeros((4, 8, 24), "f")
        self.assertIs(self.b.prepare(f, fields, None), fields)
        with self.assertRaises(ValueError):
            self.b.prepare(f, fields, self.base)
        with self.assertRaises(ValueError):
            self.a.prepare(f, fields, None)
        x = self.a.prepare(f, fields, self.base)
        self.assertEqual(x.shape, (4, 8, 29))
        np.testing.assert_array_equal(x[..., 24:27], self.base)
        np.testing.assert_array_equal(x[..., 27], np.tile([0, 1, 1, 1, 1, 0, 0, 0], (4, 1)))
        np.testing.assert_array_equal(x[..., 28], 1)

    def test_heads_and_general_input(self):
        self.assertEqual(sum(p.numel() for p in self.a.parameters()), 2027)
        self.assertEqual(sum(p.numel() for p in self.b.parameters()), 2169)
        with self.assertRaises(ValueError):
            Route("unknown")
        f = frame(0.4)
        with self.assertRaises(ValueError):
            Reconstruction(self.a)(f)
        with self.assertRaises(ValueError):
            Reconstruction(self.b)(f, self.base)
        bright = Reconstruction(self.a)(f, self.base)
        dark = Reconstruction(self.a)(f, np.zeros_like(self.base))
        self.assertGreater(np.mean(bright - dark), 0.1)

    def test_invalid_input_cannot_reset_history(self):
        bad = (None, self.base[:2], np.full_like(self.base, np.nan), self.base - 1, self.base + 1)
        for model, base, invalid in ((self.a, self.base, bad), (self.b, None, [self.base])):
            render = Reconstruction(model)
            render(frame(0.4, reset=True), base)
            render(frame(0.3, position=1), base)
            previous = render.last
            for invalid_base in invalid:
                with self.assertRaises(ValueError):
                    render(frame(0.2, reset=True), invalid_base)
                self.assertIs(render.last, previous)
                self.assertFalse(render.fixed)
            render(frame(0.3, position=2), base)
            self.assertEqual(render.age, 2)

    def test_constant_colors_switch_and_reset(self):
        for model, base, length in ((self.a, self.base, 2), (self.b, None, 12)):
            render = Reconstruction(model, length=length, sparse=model.kind == "b")
            for i, pose in enumerate([0, 0, 1, 2, 3, 3, 4]):
                y = render(frame(0.4, position=pose, reset=i == 0), base)
                self.assertEqual(render.fixed, i in (0, 1, 5))
                np.testing.assert_allclose(y, 0.4, atol=2e-6)
            cut = frame(0.2, position=7, reset=True)
            np.testing.assert_array_equal(render(cut, base), Reconstruction(model)(cut, base))
            self.assertEqual(render.age, 1)
            self.assertTrue(render.fixed)

    def test_route_weight_checks(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "check.npz"
            cfg = dict(kind="a", seed=2687)
            self.a.save(path, cfg)
            copy, meta = Route.restore(path, "a")
            self.assertEqual(meta, cfg)
            for p, q in zip(self.a.parameters(), copy.parameters(), strict=True):
                torch.testing.assert_close(p, q, rtol=0, atol=0)
            with self.assertRaises(FileExistsError):
                self.a.save(path, cfg)
            with self.assertRaises(ValueError):
                Route.restore(path, "b")
            with np.load(path, allow_pickle=False) as weights:
                state = dict(weights)
            key = "gate.net.0.bias"
            p = state[key]
            for invalid in (
                {key: np.full_like(p, np.nan)},
                {key: p[:-1]},
                {key: p.astype("f8")},
                dict(version=2),
                dict(extra=0),
            ):
                np.savez(path, **(state | invalid))
                with self.assertRaises(ValueError):
                    Route.restore(path, "a")


if __name__ == "__main__":
    unittest.main()
