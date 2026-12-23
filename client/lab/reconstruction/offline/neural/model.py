"""递归的两倍重建网络。输出是几个现成颜色的凸组合，不凭空造纹理。

两条路线共用这一套结构和预算：
- scratch：历史、本帧按抖动位置做的 3×3 加权滤波。
- correct：再多一个通用算法（FSR 3 类）的结果当候选和输入。
"""

import torch
from torch import nn
from torch.nn import functional as F


def _grid(h, w, device=None):
    y, x = torch.meshgrid(
        torch.arange(h, device=device) + 0.5, torch.arange(w, device=device) + 0.5, indexing="ij"
    )
    return torch.stack([x, y])[None].float()


def sample(image, points, mode="bilinear"):
    """按像素中心坐标（通道 x、y）取样，出界取边缘。"""
    h, w = image.shape[-2:]
    scale = torch.tensor([2 / w, 2 / h], dtype=points.dtype).view(1, 2, 1, 1)
    grid = (points * scale - 1).permute(0, 2, 3, 1)
    return F.grid_sample(image, grid, mode=mode, padding_mode="border", align_corners=False)


def dilate(motion, depth):
    """取 3×3 内最近那一点的运动，让实体边缘跟着实体走。"""
    n, _, h, w = depth.shape
    _, index = F.max_pool2d(-depth, 3, 1, 1, return_indices=True)
    return motion.flatten(2).gather(2, index.flatten(2).expand(-1, 2, -1)).view(n, 2, h, w)


def warp(image, motion):
    """按绘制像素单位的运动（指向上一帧）把上一帧搬到本帧，支持两倍尺寸。"""
    h, w = image.shape[-2:]
    factor = h // motion.shape[-2]
    if factor > 1:
        motion = F.interpolate(motion, scale_factor=factor, mode="bilinear", align_corners=False)
    mode = "bicubic" if factor > 1 else "bilinear"
    return sample(image, _grid(h, w) + motion * factor, mode).clamp(0, 1)


def taps(color, jitter):
    """每个输入像素周围 3×3 个实测样本，及它们到四个输出子像素中心的距离平方。

    输入像素 i 实际取样于 i+0.5-jitter。返回 (n,3,9,h,w) 与 (n,4,9,h,w)，
    四个子像素按 pixel_shuffle 的顺序排列。
    """
    n, _, h, w = color.shape
    near = F.unfold(F.pad(color, (1, 1, 1, 1), "replicate"), 3).view(n, 3, 9, h, w)
    offsets = torch.tensor([[x, y] for y in (-1, 0, 1) for x in (-1, 0, 1)], dtype=color.dtype)
    centers = torch.tensor(
        [[-0.25, -0.25], [0.25, -0.25], [-0.25, 0.25], [0.25, 0.25]], dtype=color.dtype
    )
    at = offsets[None, None] - jitter[:, None, None]
    distance = ((at - centers[None, :, None]) ** 2).sum(-1)
    return near, distance[..., None, None].expand(-1, -1, -1, h, w)


def _shuffle(x):
    """(n,4,3,h,w) 按子像素排成两倍尺寸的 RGB。"""
    return F.pixel_shuffle(x.transpose(1, 2).flatten(1, 2), 2)


def blend(near, weights):
    """按子像素的 9 个权重混合样本，得到 (n,4,3,h,w)。"""
    return torch.einsum("nckhw,nskhw->nschw", near, weights)


def _block(a, b):
    return nn.Sequential(nn.Conv2d(a, b, 3, padding=1), nn.LeakyReLU(0.1))


class Net(nn.Module):
    """三层小 U 形网络，工作在绘制分辨率。"""

    BASE = 21

    def __init__(self, correct, width=(12, 24, 32)):
        super().__init__()
        self.correct = correct
        a, b, c = width
        inputs = self.BASE + (12 if correct else 0)
        self.first = nn.Sequential(_block(inputs, a), _block(a, a))
        self.second = nn.Sequential(_block(a, b), _block(b, b))
        self.third = nn.Sequential(_block(b, c), _block(c, c))
        self.merge2 = nn.Sequential(nn.Conv2d(b + c, b, 1), nn.LeakyReLU(0.1), _block(b, b))
        self.merge1 = nn.Sequential(nn.Conv2d(a + b, a, 1), nn.LeakyReLU(0.1), _block(a, a))
        # 36 个滤波系数，加每个子像素对各候选的权重。
        self.kinds = 3 if correct else 2
        self.head = nn.Conv2d(a, 36 + 4 * self.kinds, 1)
        with torch.no_grad():
            self.head.weight *= 0.1
            self.head.bias.zero_()
            # 起步时偏向历史，有通用结果时偏向它，省掉一段摸索。
            bias = self.head.bias[36:].view(self.kinds, 4)
            bias[0] = 2.0
            if correct:
                bias[2] = 2.0

    def forward(self, f, history, previous_depth):
        """`f` 是本帧（单帧的字典），历史为上一帧输出；首帧传 None。返回输出与本帧深度。"""
        color, depth = f["color"], f["depth"]
        motion = dilate(f["motion"], depth)
        jitter = f["jitter"]
        values, distance = taps(color, jitter)
        prior = -2.5 * distance
        spatial = _shuffle(blend(values, prior.softmax(2)))
        h, w = depth.shape[-2:]
        if history is None:
            warped = spatial
            gone = torch.ones_like(depth)
        else:
            warped = warp(history, motion)
            before = sample(previous_depth, _grid(h, w) + motion)
            gone = ((depth - before).abs() / depth.clamp(min=1e-3) * 10).clamp(0, 1)
        n = len(color)
        inside = [
            color,
            (F.pixel_unshuffle(warped, 2) - color.repeat_interleave(4, 1)) * 4,
            depth.clamp(min=0.05).log() / 6,
            gone,
            f["reactive"],
            (motion.norm(dim=1, keepdim=True) / 4).clamp(0, 1),
            jitter.view(n, 2, 1, 1).expand(-1, -1, h, w),
        ]
        if self.correct:
            general = F.pixel_unshuffle(f["general"], 2)
            inside.append((general - color.repeat_interleave(4, 1)) * 4)
        x = torch.cat(inside, 1)
        x1 = self.first(x)
        x2 = self.second(F.avg_pool2d(x1, 2))
        x3 = self.third(F.avg_pool2d(x2, 2))
        up = lambda t, like: F.interpolate(t, size=like.shape[-2:], mode="nearest")
        x2 = self.merge2(torch.cat([x2, up(x3, x2)], 1))
        x1 = self.merge1(torch.cat([x1, up(x2, x1)], 1))
        out = self.head(x1).float()
        kernel = (out[:, :36].view(n, 4, 9, h, w) + prior).softmax(2)
        current = _shuffle(blend(values, kernel))
        weights = out[:, 36:].view(n, self.kinds, 4, h, w)
        if history is None:
            weights = torch.cat([weights[:, :1] - 20, weights[:, 1:]], 1)
        weights = weights.softmax(1)
        candidates = [warped, current] + ([f["general"]] if self.correct else [])
        result = sum(
            c * F.pixel_shuffle(weights[:, i], 2) for i, c in enumerate(candidates)
        )
        return result, depth


def restore(state):
    """按检查点里的张量形状建出同样宽度的网络并装入。"""
    weights = state["model"]
    width = tuple(weights[f"{n}.0.0.weight"].shape[0] for n in ("first", "second", "third"))
    net = Net(state["route"] == "correct", width)
    net.load_state_dict(weights)
    return net.eval()


def count(model, correct, h=64, w=64):
    """卷积的乘加次数，按每个输入像素算。"""
    total = []

    def hook(m, i, o):
        total.append(m.weight.numel() * o.shape[-1] * o.shape[-2])

    handles = [m.register_forward_hook(hook) for m in model.modules() if isinstance(m, nn.Conv2d)]
    f = {
        "color": torch.zeros(1, 3, h, w),
        "depth": torch.ones(1, 1, h, w),
        "motion": torch.zeros(1, 2, h, w),
        "reactive": torch.zeros(1, 1, h, w),
        "general": torch.zeros(1, 3, 2 * h, 2 * w),
        "jitter": torch.zeros(1, 2),
    }
    with torch.no_grad():
        model(f, None, None)
    for x in handles:
        x.remove()
    return sum(total) / (h * w)
