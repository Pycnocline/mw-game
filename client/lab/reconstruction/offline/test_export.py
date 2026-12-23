"""按着色器的下标顺序读取导出数据，检查位模式、矩阵布局和层间结果。"""

from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
import zlib

import numpy as np
import torch
from torch.nn import functional as F

from paired.export import encode, main
from paired.networks import Route


def _pointwise(x, data, groups):
    # 矩阵以列为单位读取，四个输出共享一个输入分量。
    n = x.shape[-1] // 4
    w = data[: groups * n * 16].reshape(groups, n, 4, 4)
    bias = data[groups * n * 16 :]
    return torch.einsum("...ki,okij->...oj", x.unflatten(-1, (n, 4)), w).flatten(-2) + bias


def _logits(x, data):
    y = F.leaky_relu(_pointwise(x, data[:400], 4), 0.12)
    w = data[400:544].reshape(9, 16)
    # 复制外侧一圈，按左上到右下的顺序逐点累加。
    h, width, _ = y.shape
    padded = F.pad(y.permute(2, 0, 1), (1, 1, 1, 1), "replicate").permute(1, 2, 0)
    spatial = data[544:560]
    for i in range(9):
        r, c = divmod(i, 3)
        spatial = spatial + padded[r : r + h, c : c + width] * w[i]
    hidden = _pointwise(F.leaky_relu(spatial, 0.12), data[560:832], 4)
    return _pointwise(F.leaky_relu(hidden, 0.12), data[832:], 3)


def _gate(x, data):
    w = data[:80].reshape(2, 10, 4)
    hidden = torch.einsum("ni,gij->ngj", x, w).flatten(1) + data[80:88]
    return F.leaky_relu(hidden, 0.1) @ data[88:96, None] + data[96]


def check_layers(model, data):
    """对比两个滤波器的 12 个输出通道和融合门的线性输出。"""
    rng = torch.Generator().manual_seed(2687)
    x = torch.rand(5, 9, 24, generator=rng)
    for i, net in enumerate((model.still, model.motion)):
        part = data[i * 1036 : (i + 1) * 1036]
        expected = net.net(x.permute(2, 0, 1)[None])[0].permute(1, 2, 0)
        torch.testing.assert_close(_logits(x, part), expected, atol=1e-5, rtol=1e-5)
    features = torch.rand(29, 10, generator=rng)
    torch.testing.assert_close(_gate(features, data[2072:]), model.gate.net(features))


class Export(unittest.TestCase):
    def setUp(self):
        root = TemporaryDirectory()
        self.addCleanup(root.cleanup)
        self.path = Path(root.name) / "weights.npz"

    @torch.no_grad()
    def test_format_and_shader_order(self):
        model = Route("b")
        # 初始的输出层是零，先填充所有层才能发现错序和漏写。
        rng = torch.Generator().manual_seed(3201)
        for p in model.parameters():
            p.uniform_(-0.4, 0.4, generator=rng)
        model.still.net[0].weight[0, 0] = 1.0
        model.motion.net[4].bias[1] = -0.0
        model.save(self.path, dict(kind="b", train=["private/path"]))
        encoded = encode(self.path)
        lines = encoded.split(b"\n")
        self.assertEqual(lines[0], b"MWAIB1")
        self.assertEqual(lines[-1], b"")
        self.assertEqual(len(lines[1:-2]), 543)
        self.assertTrue(lines[1].startswith(b"0000803f"))
        for line in lines[1:-2]:
            self.assertRegex(line, b"^[0-9a-f]{32}$")
        raw = bytes.fromhex(b"".join(lines[1:-2]).decode("ascii"))
        self.assertEqual(lines[-2], f"{zlib.adler32(raw):08x}".encode("ascii"))
        self.assertEqual(len(raw), 8688)
        self.assertEqual(raw[-12:], bytes(12))
        # 按原始位模式核对全部参数，连负零的符号也不得丢失。
        words = np.frombuffer(raw[:-12], dtype="<u4")
        expected = np.concatenate([p.numpy().ravel() for p in model.parameters()]).view(np.uint32)
        np.testing.assert_array_equal(np.sort(words), np.sort(expected))
        values = np.frombuffer(raw, dtype="<f4").astype(np.float32)
        check_layers(model, torch.from_numpy(values))

    def test_reject_correction_route(self):
        Route("a").save(self.path, dict(kind="a"))
        with self.assertRaises(ValueError):
            encode(self.path)

    def test_reject_nonfinite(self):
        model = Route("b")
        with torch.no_grad():
            model.motion.net[2].bias[7] = torch.nan
        model.save(self.path, dict(kind="b"))
        with self.assertRaises(ValueError):
            encode(self.path)

    def test_no_overwrite(self):
        Route("b").save(self.path, dict(kind="b"))
        out = self.path.with_suffix(".txt")
        out.write_bytes(b"original")
        with patch("sys.argv", ["paired.export", str(self.path), str(out)]):
            with self.assertRaises(FileExistsError):
                main()
        self.assertEqual(out.read_bytes(), b"original")


if __name__ == "__main__":
    unittest.main()
