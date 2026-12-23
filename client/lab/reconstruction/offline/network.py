"""以同一个空间核处理三个颜色通道，预测局部重建系数。"""

import torch
from torch import nn
from torch.nn import functional as F


class Filter(nn.Module):
    """输入通道为四路采样、抖动位置、运动、反应遮罩和样本统计。"""

    def __init__(self, width=16):
        super().__init__()
        self.width = width
        self.net = nn.Sequential(
            nn.Conv2d(24, width, 1),
            nn.LeakyReLU(0.12),
            nn.Conv2d(width, width, 3, padding=1, padding_mode="replicate", groups=width),
            nn.LeakyReLU(0.12),
            nn.Conv2d(width, width, 1),
            nn.LeakyReLU(0.12),
            nn.Conv2d(width, 12, 1),
        )
        last = self.net[-1]
        nn.init.zeros_(last.weight)
        nn.init.zeros_(last.bias)
        with torch.no_grad():
            last.bias[:4] = torch.tensor([-1.0, 1.0, 0.25, -0.5])
        # 把四个方向以及四个对角的色差排成可与逐像素系数点乘的序列。
        bank = torch.eye(9).reshape(9, 1, 3, 3)
        bank = torch.cat([bank[:4], bank[5:]]) - bank[4]
        self.register_buffer("difference", bank.repeat(3, 1, 1, 1))

    def forward(self, x):
        """从候选颜色和周围的局部差值重建，平坦纯色不受改变。"""
        a, b, c, d, meta = torch.split(x, [3, 3, 3, 3, 12], 1)
        features = torch.cat([(a - b) * 9, b * 2 - 1, (c - b) * 9, (d - c) * 12, meta], 1)
        taps = self.net(features)
        prob = taps[:, :4].softmax(1)
        result = sum(k * v for k, v in zip(prob.split(1, 1), (a, b, c, d)))
        high = F.conv2d(F.pad(result, (1, 1, 1, 1), "replicate"), self.difference, groups=3)
        weights = 0.28 * torch.tanh(taps[:, 4:])
        detail = sum(
            k * v
            for k, v in zip(weights.split(1, 1), high.reshape(len(x), 3, 8, *x.shape[2:]).unbind(2))
        )
        return (result + detail).clamp(0, 1)


class Models(nn.Module):
    """两个小滤波器只激活其一。固定相机额外使用逐像素历史融合器。"""

    def __init__(self):
        super().__init__()
        from gate import Gate

        self.still = Filter()
        self.motion = Filter()
        self.gate = Gate()

    def save(self, path, config):
        """只保存不可执行的数值与训练记录，禁止覆盖。"""
        import numpy as np
        import json

        params = {k: v.detach().cpu().numpy() for k, v in self.named_parameters()}
        with path.open("xb") as f:
            np.savez(f, version=1, config=json.dumps(config, allow_nan=False), **params)

    @classmethod
    def load(cls, path):
        """限制结构、参数名、类型和形状，不反序列化对象。"""
        import numpy as np
        import json

        model = cls()
        with torch.no_grad(), np.load(path, allow_pickle=False) as f:
            expected = {k for k, _ in model.named_parameters()} | {"config", "version"}
            if (
                len(f.files) != len(expected)
                or set(f.files) != expected
                or f["version"].item() != 1
            ):
                raise ValueError("模型版本或参数列表错误")
            cfg = json.loads(f["config"].item())
            for k, p in model.named_parameters():
                a = f[k]
                if a.shape != tuple(p.shape) or a.dtype != np.float32 or not np.isfinite(a).all():
                    raise ValueError("权重维度或数值无效")
                p.copy_(torch.from_numpy(a))
        return model.eval(), cfg
