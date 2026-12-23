"""读压缩后的训练序列（每段一个目录，或一个 npz），按与评测相同的映射送进网络。"""

from pathlib import Path

import numpy as np
import torch

# 两条路线都不读自研结果；通用结果只在“修正”路线当输入，从不当监督。
KEYS = ("color", "depth", "motion", "reactive", "reference", "general", "jitter", "exposure")


def shown(rgb, exposure):
    """线性亮度按输入曝光映射到 [0,1]，与离线评测一致。"""
    x = rgb.clamp(min=0) * exposure
    return (x / (1 + x)) ** (1 / 2.2)


def load(path, keys=KEYS):
    """目录按内存映射读，整库放得下多少段由磁盘决定；npz 整段读进内存。"""
    path = Path(path)
    if path.is_dir():
        # 写时复制的映射：从不写回，只是让 torch 接受。
        return {k: torch.from_numpy(np.load(path / f"{k}.npy", mmap_mode="c")) for k in keys}
    with np.load(path) as f:
        return {k: torch.from_numpy(f[k]) for k in keys}


def clips(root):
    """目录下所有序列，按名字排序，划分只由目录决定。"""
    found = sorted(
        p for p in Path(root).iterdir() if p.suffix == ".npz" or (p.is_dir() and not p.suffix)
    )
    if not found:
        raise ValueError(f"{root} 没有序列")
    return found


def frames(seq, index, top=0, left=0, size=None):
    """取若干帧的同一块画面，返回网络坐标系下的张量，通道在前。"""
    h, w = seq["depth"].shape[1:3]
    ch, cw = (h, w) if size is None else size
    low = (slice(top, top + ch), slice(left, left + cw))
    high = (slice(2 * top, 2 * (top + ch)), slice(2 * left, 2 * (left + cw)))
    exposure = seq["exposure"][index].view(-1, 1, 1, 1)

    def take(name, window):
        x = seq[name][index][(slice(None), *window)].float()
        return x.unsqueeze(1) if x.ndim == 3 else x.permute(0, 3, 1, 2)

    motion = take("motion", low)
    # 运动按整幅归一化，换成这块画面里的绘制像素。
    motion = motion * torch.tensor([w, h], dtype=torch.float32).view(1, 2, 1, 1)
    return {
        "color": shown(take("color", low), exposure),
        "depth": take("depth", low),
        "motion": motion,
        "reactive": take("reactive", low) / 255,
        "general": shown(take("general", high), exposure),
        "reference": shown(take("reference", high), exposure),
        "jitter": seq["jitter"][index],
    }
