"""读压缩样本（每段一个 .npy 目录或一个 npz），与修正路线用同一套格式和色调映射。

每段含 color、depth（视距）、motion、reactive、reference、jitter、exposure。
读进内存时转成 `step.step` 用的半精度张量。
"""

from pathlib import Path

import numpy as np
import torch

# 引擎近裁剪面，用来把视距换成近 0 远 1 的深度。
NEAR = 0.035


def shown(rgb, exposure):
    """线性亮度按输入曝光映射到 [0,1]，与离线评测一致。"""
    x = np.maximum(rgb.astype(np.float32), 0) * exposure[:, None, None, None]
    return (x / (1 + x)) ** (1 / 2.2)


def clip(path, reference=True):
    """读一段。reference 为假时不读监督目标，推理用。"""
    path = Path(path)
    if path.is_dir():
        get = lambda k: np.load(path / f"{k}.npy", mmap_mode="r")
    else:
        get = np.load(path).__getitem__
    exposure = np.asarray(get("exposure"), np.float32)
    half = lambda x: torch.from_numpy(np.ascontiguousarray(x, dtype=np.float16))
    chw = lambda x: half(x).permute(0, 3, 1, 2).contiguous()
    ratio = exposure / np.concatenate([exposure[:1], exposure[:-1]])
    seq = dict(
        rgb=chw(shown(get("color"), exposure)),
        depth=half(1 - NEAR / np.maximum(get("depth"), NEAR))[:, None],
        motion=chw(get("motion")),
        reactive=half(get("reactive") / 255)[:, None],
        jitter=torch.from_numpy(np.array(get("jitter"), np.float32)),
        ratio=torch.from_numpy(ratio),
    )
    if reference:
        seq["target"] = chw(shown(get("reference"), exposure))
    return seq


def paths(root):
    """目录下所有序列，按名字排序。"""
    found = sorted(
        p for p in Path(root).iterdir() if p.suffix == ".npz" or (p.is_dir() and not p.suffix)
    )
    if not found:
        raise ValueError(f"{root} 没有序列")
    return found


def batch(data, rng, count, length, crop):
    """返回按时间排列的帧列表。crop 为绘制网格边长。"""
    rows = []
    for _ in range(count):
        seq = data[int(rng.integers(len(data)))]
        n, _, h, w = seq["rgb"].shape
        t = int(rng.integers(n - length + 1))
        x, y = int(rng.integers(w - crop + 1)), int(rng.integers(h - crop + 1))
        flips = [d for d, on in ((3, rng.random() < 0.5), (2, rng.random() < 0.5)) if on]
        row = {}
        for key in ("rgb", "depth", "motion", "reactive", "target"):
            s = 2 if key == "target" else 1
            part = seq[key][t : t + length, :, s * y : s * (y + crop), s * x : s * (x + crop)]
            row[key] = part.float().flip(flips) if flips else part.float()
        sign = torch.tensor([-1.0 if 3 in flips else 1.0, -1.0 if 2 in flips else 1.0])
        # 裁剪后运动仍按整幅归一化，换算到小块。
        scale = torch.tensor([w / crop, h / crop])
        row["motion"] = row["motion"] * (sign * scale).view(1, 2, 1, 1)
        row["jitter"] = seq["jitter"][t : t + length] * sign
        row["ratio"] = seq["ratio"][t : t + length]
        rows.append(row)
    return [{k: torch.stack([r[k][i] for r in rows]) for k in rows[0]} for i in range(length)]
