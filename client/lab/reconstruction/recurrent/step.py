"""单帧推进：重投影历史、组装输入、按网络给出的系数合成输出。"""

import torch
from torch.nn import functional as F

from net import TAPS


def _grid(motion, size):
    """当前像素中心加运动得到上一帧归一化坐标。motion 为 (B,2,h,w)。"""
    b, (h, w) = motion.shape[0], size
    y = (torch.arange(h, dtype=torch.float32) + 0.5) / h
    x = (torch.arange(w, dtype=torch.float32) + 0.5) / w
    base = torch.stack(torch.meshgrid(x, y, indexing="xy"))
    if motion.shape[2:] != (h, w):
        motion = F.interpolate(motion, size, mode="bilinear", align_corners=False)
    return (base[None].expand(b, -1, -1, -1) + motion).permute(0, 2, 3, 1) * 2 - 1


def dilate(motion, depth):
    """取 3×3 内最近表面的运动，减少轮廓拖影。深度近 0 远 1。"""
    b, _, h, w = motion.shape
    _, index = F.max_pool2d(-depth, 3, 1, 1, return_indices=True)
    return motion.flatten(2).gather(2, index.flatten(2).expand(-1, 2, -1)).view(b, 2, h, w)


def expose(image, ratio):
    """显示映射下换曝光，ratio 为本帧比上帧。"""
    base = image.clamp(0, 1) ** 2.2
    return (base * ratio / (1 + base * (ratio - 1))).clamp_min(1e-8) ** (1 / 2.2)


def step(net, frame, state):
    """frame 含 rgb、depth、motion、reactive、jitter、ratio。state 为上一帧结果或 None。"""
    rgb, depth, reactive = frame["rgb"], frame["depth"], frame["reactive"]
    b, _, h, w = rgb.shape
    motion = dilate(frame["motion"], depth)
    near = 1 - depth  # 反向量，越近越大
    jitter = frame["jitter"].view(b, 2, 1, 1)
    up = F.interpolate(rgb, scale_factor=2, mode="bilinear", align_corners=False)
    if state is None:
        history, valid, change = up, rgb.new_zeros(b, 1, h, w), rgb.new_ones(b, 1, h, w)
    else:
        grid = _grid(motion, (2 * h, 2 * w))
        history = F.grid_sample(state["out"], grid, "bicubic", "border", False).clamp(0, 1)
        history = expose(history, frame["ratio"].view(b, 1, 1, 1))
        inside = (grid.abs().amax(-1) <= 1).float()[:, None]
        history = history * inside + up * (1 - inside)
        valid = F.avg_pool2d(inside, 2)
        old = F.grid_sample(state["near"], _grid(motion, (h, w)), "bilinear", "border", False)
        change = ((old - near).abs() / (near + 1e-4)).clamp(0, 1)
    speed = (motion * motion.new_tensor([w, h]).view(1, 2, 1, 1)).norm(dim=1, keepdim=True)
    x = torch.cat(
        [
            rgb * 2 - 1,
            (F.pixel_unshuffle(history, 2) - rgb.repeat_interleave(4, 1)) * 4,
            valid,
            change * valid,
            speed.clamp(0, 4) / 2,
            reactive,
            jitter.expand(-1, -1, h, w) * 2,
            depth,
        ],
        1,
    )
    raw = net(x)
    out = _compose(raw, rgb, history, jitter, state is None)
    return out, {"out": out, "near": near}


def _compose(raw, rgb, history, jitter, first):
    """对四个子像素分别在 3×3 实测样本上做归一化滤波，再与历史混合。"""
    b, _, h, w = rgb.shape
    taps = F.unfold(F.pad(rgb, (1, 1, 1, 1), "replicate"), 3).view(b, 3, TAPS, 1, h, w)
    offset = torch.tensor([-1.0, 0.0, 1.0])
    dy, dx = torch.meshgrid(offset, offset, indexing="ij")
    sub = torch.tensor([-0.25, 0.25])
    sy, sx = torch.meshgrid(sub, sub, indexing="ij")
    jx, jy = jitter[:, 0].view(b, 1, 1), jitter[:, 1].view(b, 1, 1)
    # 样本在绘制像素中心减抖动处，越近的抽头先验权重越高。
    ex = dx.reshape(TAPS, 1) - jx - sx.reshape(1, 4)
    ey = dy.reshape(TAPS, 1) - jy - sy.reshape(1, 4)
    prior = -(ex**2 + ey**2) / (2 * 0.45**2)
    logits = raw[:, : 4 * TAPS].view(b, TAPS, 4, h, w) + prior[..., None, None]
    weights = logits.softmax(1)
    color = (taps * weights[:, None]).sum(2)  # b,3,4,h,w
    color = F.pixel_shuffle(color.reshape(b, 12, h, w), 2)
    if first:
        return color
    alpha = F.pixel_shuffle(torch.sigmoid(raw[:, 4 * TAPS :]), 2)
    return history + (color - history) * alpha
