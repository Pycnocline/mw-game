"""小型三层编解码网络：只预测滤波系数与历史权重，颜色来自实测样本和历史。"""

import torch
from torch import nn
from torch.nn import functional as F

INPUTS = 22
TAPS = 9


def _conv(i, o, k=3, stride=1):
    return nn.Sequential(nn.Conv2d(i, o, k, stride, k // 2), nn.LeakyReLU(0.1))


class Net(nn.Module):
    """输入输出都在绘制网格上，四个输出子像素各有 9 个抽头权重和 1 个混合权重。"""

    def __init__(self):
        super().__init__()
        self.head = nn.Sequential(_conv(INPUTS, 16, 1), _conv(16, 16))
        self.down1 = nn.Sequential(_conv(16, 24, stride=2), _conv(24, 24), _conv(24, 24))
        self.down2 = nn.Sequential(_conv(24, 32, stride=2), _conv(32, 32))
        self.up1 = _conv(32, 24, 1)
        self.dec1 = _conv(24, 24)
        self.up0 = _conv(24, 16, 1)
        self.dec0 = _conv(16, 16)
        self.out = nn.Conv2d(16, 4 * (TAPS + 1), 1)
        nn.init.zeros_(self.out.weight)
        nn.init.zeros_(self.out.bias)
        with torch.no_grad():
            self.out.bias[4 * TAPS :] = -2.0

    def forward(self, x):
        """宽高须为 4 的倍数。"""
        a = self.head(x)
        b = self.down1(a)
        c = self.down2(b)
        b = self.dec1(b + F.interpolate(self.up1(c), scale_factor=2))
        a = self.dec0(a + F.interpolate(self.up0(b), scale_factor=2))
        return self.out(a)


def cost(net, size=64):
    """按卷积实际输出尺寸统计每个绘制像素的乘加次数。"""
    total = []

    def hook(m, _, y):
        total.append(y.shape[2] * y.shape[3] * m.weight.numel())

    hooks = [m.register_forward_hook(hook) for m in net.modules() if isinstance(m, nn.Conv2d)]
    with torch.no_grad():
        net(torch.zeros(1, INPUTS, size, size))
    for h in hooks:
        h.remove()
    return sum(total) / size**2


if __name__ == "__main__":
    model = Net()
    print("参数", sum(p.numel() for p in model.parameters()), "每输入像素乘加", cost(model))
