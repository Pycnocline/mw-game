"""仅使用合成输入，验证静止门控的历史限制和训练集边界。"""

from pathlib import Path
from types import SimpleNamespace
import unittest
from unittest.mock import Mock

import numpy as np

try:
    import torch
except ModuleNotFoundError as error:
    if error.name != "torch":
        raise
    raise unittest.SkipTest("未安装离线门控训练依赖") from error

from dataset import Inputs
from gate import Gate, fit


class GateTests(unittest.TestCase):
    """检查稳定权重布局、归一化色差和当前帧优先的条件。"""

    def setUp(self):
        self.gate = Gate()
        self.x = torch.full((2, 3, 10), 0.4)
        self.x[..., 3:7] = 0
        self.old = torch.full((2, 3, 3), 0.42)
        self.guides = torch.zeros((2, 3, 2))

    def test_layout_and_innovation(self):
        self.assertEqual(sum(p.numel() for p in self.gate.parameters()), 97)
        self.assertEqual(list(self.gate.state_dict()), [
            "net.0.weight", "net.0.bias", "net.2.weight", "net.2.bias",
        ])
        # 只接通归一化色差一路。已知当前差 0.04，窄核样本量为 4。
        self.x[..., 5:7] = torch.tensor([0.5, 0.1])
        self.x[..., 7:] = 0.44
        with torch.no_grad():
            for p in self.gate.parameters():
                p.zero_()
            self.gate.net[0].weight[0, 5] = 1
            self.gate.net[2].weight[0, 0] = 1
        actual = self.gate(self.x, self.old, self.guides, 1.0, 4)
        scale = 0.005 + 0.5 * (0.20 * 0.1 + 0.25 * 0.04)
        expected = 0.4 + 0.02 * 0.995 / (1 + np.exp(-0.02 / scale))
        torch.testing.assert_close(actual, torch.full_like(actual, expected), atol=1e-6, rtol=0)

    def test_exposure_and_age(self):
        # 已知旧曝光下线性光强为 1，曝光加倍后映射为 2/3。
        self.old.fill_(0.5 ** (1 / 2.2))
        self.x[..., :3] = (2 / 3) ** (1 / 2.2)
        actual = self.gate(self.x, self.old, self.guides, 2.0, 1)
        torch.testing.assert_close(actual, self.x[..., :3], atol=1e-6, rtol=0)
        with self.assertRaises(ValueError):
            self.gate(self.x, self.old, self.guides, 1.0, 0)

    def test_release_history(self):
        self.x[0, 0, 3] = 1
        self.x[0, 1, 4] = 1
        self.guides[1, 0, 0] = 1
        self.guides[1, 1, 1] = 1
        self.old[:, 2, 1] = 0.9
        actual = self.gate(self.x, self.old, self.guides, 1.0, 10)
        torch.testing.assert_close(actual, self.x[..., :3], rtol=0, atol=0)

    def test_clamp_and_channel_consistency(self):
        with torch.no_grad():
            self.gate.net[-1].bias.fill_(100)
        self.old[..., 0] = 0.38
        actual = self.gate(self.x, self.old, self.guides, 1.0, 30)
        expected = self.x[..., :3] * 0.005 + self.old * 0.995
        torch.testing.assert_close(actual, expected, atol=1e-6, rtol=0)


def _clips():
    items = []
    for seed in range(8):
        frames = [
            dict(reset=i == 0, eye=[0, 0, 0], forward=[0, 0, -1], up=[0, 1, 0],
                 near=0.1, far=100, jitter=[0, 0], exposure=1)
            for i in range(32)
        ]
        meta = dict(split="train", path="still", seed=seed, display=[8, 6], frames=frames)
        items.append(SimpleNamespace(label=str(seed), meta=meta, inputs=Mock(), target=Mock()))
    return items


class FitTests(unittest.TestCase):
    """训练应先验证全部序列，只读取低分输入与训练参考。"""

    def test_reject_before_reading(self):
        for key, value in (("split", "validation"), ("split", "vista"), ("path", "walk")):
            clips = _clips()
            clips[-1].meta[key] = value
            with self.subTest(key=key, value=value), self.assertRaises(ValueError):
                fit(clips, torch.nn.Identity(), 1)
            for clip in clips:
                clip.inputs.assert_not_called()
                clip.target.assert_not_called()

    def test_incomplete_or_inconsistent_history(self):
        clips = _clips()
        invalid = [clips[:-1], clips[:-1] + [clips[0]]]
        for batch in invalid:
            with self.assertRaises(ValueError):
                fit(batch, torch.nn.Identity(), 1)
        for key, value in (("reset", True), ("eye", [1, 0, 0])):
            clips = _clips()
            clips[-1].meta["frames"][12][key] = value
            with self.assertRaises(ValueError):
                fit(clips, torch.nn.Identity(), 1)
        clips = _clips()
        clips[-1].meta["frames"].pop()
        with self.assertRaises(ValueError):
            fit(clips, torch.nn.Identity(), 1)
        with self.assertRaises(ValueError):
            fit(_clips(), torch.nn.Identity(), 0)

    @unittest.skipUnless(Path(__file__).with_name("_still.so").is_file(), "需先编译静止采样器")
    def test_reproducible_fit_and_frozen_filter(self):
        self.addCleanup(torch.set_num_threads, torch.get_num_threads())
        torch.set_num_threads(1)
        clips = _clips()

        def frame(clip, i):
            shade = 0.35 + (0.03 if i % 2 else 0) + 0.01 * clip.meta["seed"]
            return Inputs([8, 6], clip.meta["frames"][i], np.full((3, 4, 3), shade, np.float32),
                          np.ones((3, 4), np.float32), np.zeros((3, 4, 2), np.float32),
                          np.zeros((3, 4), np.float32))

        for clip in clips:
            clip.inputs.side_effect = lambda i, c=clip: frame(c, i)
            clip.target.return_value = np.full((6, 8, 3), 0.35, np.float32)
        model = torch.nn.Conv2d(24, 3, 1, bias=False)
        with torch.no_grad():
            model.weight.zero_()
            model.weight[:, :3, 0, 0] = torch.eye(3)
        original = model.weight.detach().clone()
        a = fit(clips, model, 2)
        b = fit(reversed(clips), model, 2)
        self.assertTrue(model.training)
        self.assertIsNone(model.weight.grad)
        torch.testing.assert_close(model.weight, original, atol=0, rtol=0)
        self.assertFalse(a.training)
        self.assertGreater(a.net[-1].weight.abs().sum().item(), 0)
        for left, right in zip(a.parameters(), b.parameters()):
            torch.testing.assert_close(left, right, atol=0, rtol=0)
        for clip in clips:
            self.assertEqual(clip.inputs.call_count, 64)
            self.assertEqual(clip.target.call_count, 64)


if __name__ == "__main__":
    unittest.main()
