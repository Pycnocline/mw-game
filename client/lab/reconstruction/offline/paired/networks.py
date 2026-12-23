"""通用输出加修正，或从本作颜色和几何直接重建。"""

import json
import numpy as np
import torch
from torch import nn
from torch.nn import functional as F
from network import Filter, Models
from gate import Gate
from .data import combine


class Residual(Filter):
    """四路色差与八个方向的修正。三色共用系数，预测从通用图出发的增量。"""

    def __init__(self):
        super().__init__(14)
        self.net[0] = nn.Conv2d(29, 14, 1)
        self.net[-1] = nn.Conv2d(14, 13, 1)
        with torch.no_grad():
            self.net[-1].weight.zero_()
            self.net[-1].bias.zero_()
            self.net[-1].bias[:5] = torch.tensor([-1.0, -0.5, 0.1, -0.25, 1.5])

    def forward(self, x):
        """在通用图上加候选色差及限幅的局部细节。"""
        a, b, c, d, meta, base, depth = x.split([3, 3, 3, 3, 12, 3, 2], 1)
        features = torch.cat(
            [(a - b) * 9, b * 2 - 1, (c - b) * 9, (d - c) * 12, meta, (base - c) * 9, depth], 1
        )
        taps = self.net(features)
        weights = taps[:, :5].softmax(1)
        offset = sum(p * (v - base) for p, v in zip(weights[:, :4].split(1, 1), (a, b, c, d)))
        estimate = base + offset
        change = F.conv2d(F.pad(estimate, (1, 1, 1, 1), "replicate"), self.difference, groups=3)
        detail = sum(
            p * v
            for p, v in zip(
                (0.28 * torch.tanh(taps[:, 5:])).split(1, 1),
                change.reshape(len(x), 3, 8, *x.shape[2:]).unbind(2),
            )
        )
        return (estimate + detail).clamp(0, 1)


def new_filter(kind):
    """训练和推理使用相同的分支结构。"""
    if kind == "a":
        return Residual()
    if kind == "b":
        return Filter()
    raise ValueError("未知路线")


class Route(Models):
    """一对静止和走动滤波器，外加只在静止时工作的融合门。"""

    def validate_base(self, frame, base):
        """显式限定通用超分只接入甲。"""
        if (base is not None) != (self.kind == "a"):
            raise ValueError("修正分支必须有通用图，重建分支禁止输入通用图")
        if base is not None and (
            base.shape != (frame.display[1], frame.display[0], 3)
            or not np.isfinite(base).all()
            or base.min() < 0
            or base.max() > 1
        ):
            raise ValueError("通用输入的形状或数值错误")

    def prepare(self, frame, fields, base):
        """采样后只为甲拼接通用颜色与几何特征。"""
        self.validate_base(frame, base)
        return combine(frame, fields, base)

    def __init__(self, kind):
        nn.Module.__init__(self)
        self.kind = kind
        self.still = new_filter(kind)
        self.motion = new_filter(kind)
        self.gate = Gate()

    @classmethod
    def restore(cls, path, kind):
        """只装入指定路线的有限浮点参数。"""
        net = cls(kind)
        with np.load(path, allow_pickle=False) as data, torch.no_grad():
            config = json.loads(data["config"].item())
            fields = dict(net.named_parameters())
            if (
                set(data.files) != set(fields) | {"config", "version"}
                or len(data.files) != len(fields) + 2
                or data["version"].item() != 1
                or config["kind"] != kind
            ):
                raise ValueError("路线或文件格式不符")
            for k, p in fields.items():
                a = data[k]
                if a.dtype != "f" or a.shape != tuple(p.shape) or not np.isfinite(a).all():
                    raise ValueError("错误的参数 " + k)
                p.copy_(torch.from_numpy(a))
        return net.eval().to(memory_format=torch.channels_last), config
