"""在独立验证集或八个验收景观上，同帧对照两种现有算法与离线网络。"""

import argparse
import json
import math
from pathlib import Path
import struct
import zlib

import numpy as np

from dataset import SCENES, clips
from io import BytesIO
import hashlib
from multiprocessing import get_context

import torch

from network import Models
from temporal import Reconstruction


METHODS = ("model", "own", "general")


def _smooth(image):
    # 11×11 的可分离高斯核，标准差 1.5，边缘用反射延拓。
    kernel = np.exp(-0.5 * (np.arange(-5, 6) / 1.5) ** 2)
    kernel /= kernel.sum()
    h, w = image.shape
    cols = np.pad(image, ((0, 0), (5, 5)), mode="reflect")
    rows = np.pad(
        sum(k * cols[:, i : i + w] for i, k in enumerate(kernel)), ((5, 5), (0, 0)), mode="reflect"
    )
    return sum(k * rows[i : i + h] for i, k in enumerate(kernel))


def ssim(rgb, reference):
    """按显示亮度求局部结构相似度，在全图取算术平均。"""
    weights = np.array([0.2126, 0.7152, 0.0722])
    x, y = rgb @ weights, reference @ weights
    a, b = _smooth(x), _smooth(y)
    vx, vy = _smooth(x * x) - a * a, _smooth(y * y) - b * b
    cov = _smooth(x * y) - a * b
    light = (2 * a * b + 0.01**2) / (a * a + b * b + 0.01**2)
    contrast = (2 * cov + 0.03**2) / (vx + vy + 0.03**2)
    return float(np.mean(light * contrast))


def metrics(rgb, reference, previous):
    """时间误差为两帧残差之差的平均绝对值，首帧或重置后不计。"""
    residual = rgb - reference
    mse = float(np.mean(residual**2, dtype=np.float64))
    result = dict(
        psnr_db=-10 * math.log10(max(mse, 1e-12)), ssim=ssim(rgb, reference), temporal_mae=None
    )
    if previous is not None:
        result["temporal_mae"] = float(np.mean(np.abs(residual - previous)))
    return result, residual


def _mean(rows):
    if not rows or any(row is None for row in rows):
        return None
    result = {}
    for key in rows[0]:
        values = [row[key] for row in rows if row[key] is not None]
        result[key] = sum(values) / len(values) if values else None
    return result


def _picture(file, panels):
    # 三通道、每行无滤波的无损图。无需给训练环境加图像依赖。
    rgb = np.rint(255 * np.clip(np.concatenate(panels, axis=1), 0, 1)).astype("u1")
    h, w = rgb.shape[:2]
    raw = b"".join(b"\0" + row.tobytes() for row in rgb)

    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))

    header = struct.pack(">2I5B", w, h, 8, 2, 0, 0, 0)
    file.write_bytes(
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(raw))
        + chunk(b"IEND", b"")
    )


def init(model):
    """每个评分进程只读一份参数。"""
    global model_set
    torch.set_num_threads(1)
    model_set = model


def run(task):
    c, images = task
    model = Reconstruction(model_set)
    rows = {k: [] for k in ("model", "own", "general")}
    prev = {}
    areas = np.zeros((2, len(rows), 3), dtype=np.float64)
    for i, m in enumerate(c.meta["frames"]):
        if m["reset"]:
            prev = {}
        rgb = model(c.inputs(i))
        if not np.isfinite(rgb).all():
            raise ValueError("非有限输出")
        ref = c.target(i)
        panels = [ref, rgb, c.target(i, "own"), c.target(i, "general")]
        if i and not m["reset"]:
            change = np.abs(last - ref).mean(-1)
            masks = [change < 0.003, change > 0.03]
        for j, (key, panel) in enumerate(zip(rows, panels[1:])):
            previous = prev.get(key)
            value, diff = metrics(panel, ref, previous)
            if previous is not None:
                for k, mask in enumerate(masks):
                    areas[k, j] += [
                        mask.sum(),
                        np.abs(diff[mask]).sum(dtype="d") / 3,
                        np.abs((diff - previous)[mask]).sum(dtype="d") / 3,
                    ]
            rows[key].append(dict(value, index=i))
            prev[key] = diff
        last = ref
        if images:
            _picture(images / (c.label + f"-{i:04d}.png"), panels)
    means = {
        k: _mean([{key: v[key] for key in ("psnr_db", "ssim", "temporal_mae")} for v in series])
        for k, series in rows.items()
    }
    print(c.label, [[round(v, 7) for v in x.values()] for x in means.values()], flush=True)
    return dict(
        clip=c.label,
        path=c.meta["path"],
        frames=len(rows["model"]),
        per_frame=rows,
        scores=means,
        regions=areas.tolist(),
    )


def verify_groups(data, split):
    """验证每组种子的覆盖，避免写了一半的采集目录改变均值。"""
    if split == "vista":
        if len(data) != 16 or any(len(c.meta["frames"]) != 32 for c in data):
            raise ValueError("验收需要八景两条机位各 32 帧")
        return
    groups = {}
    for c in data:
        key = c.meta["seed"] % (1 << 61), c.meta["path"]
        groups.setdefault(key, {})[c.meta["scene"]] = len(c.meta["frames"])
    if not groups or any(
        set(g) != set(SCENES) or len(set(g.values())) != 1 for g in groups.values()
    ):
        raise ValueError("同一基础种子和机位必须覆盖四个场景，且帧数一致")


def main(a):
    """主进程校验并冻结权重，避免坏文件导致评分进程反复重启。"""
    data = clips(a.root, a.split)
    verify_groups(data, a.split)
    raw = a.weights.read_bytes()
    digest = hashlib.sha256(raw).hexdigest()
    model, training = Models.load(BytesIO(raw))
    model.to(memory_format=torch.channels_last)
    if a.report.exists():
        raise FileExistsError(a.report)
    if a.images:
        a.images.mkdir()
    with get_context("spawn").Pool(a.jobs, init, (model,)) as pool:
        rows = pool.map(run, [(c, a.images) for c in data], chunksize=1)
    methods = ("model", "own", "general")
    mean = {}
    for lane in ("all", "still", "walk"):
        samples = [r for r in rows if lane == "all" or r["path"] == lane]
        if not samples:
            continue
        mean[lane] = {k: _mean([r["scores"][k] for r in samples]) for k in methods}
        print(lane, mean[lane])
        for category, stats in zip(
            ("quiet", "changed"), np.sum([r["regions"] for r in samples], axis=0)
        ):
            mean[lane][category] = {
                k: dict(
                    pixels=int(n), color_mae=x / n if n else None, delta_mae=y / n if n else None
                )
                for k, (n, x, y) in zip(methods, stats)
            }
    result = dict(
        split=a.split,
        source=data[0].source,
        weights=digest,
        training=training,
        model_file_bytes=len(raw),
        sequences=rows,
        mean=mean,
        gpu_ms=None,
        gpu_bytes=None,
    )
    if hashlib.sha256(a.weights.read_bytes()).hexdigest() != digest:
        raise ValueError("评测过程中权重发生变化")
    with a.report.open("x") as f:
        json.dump(result, f, indent=2, allow_nan=False)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("weights", type=Path)
    parser.add_argument("report", type=Path)
    parser.add_argument("--images", type=Path)
    parser.add_argument("--jobs", type=int, default=3)
    parser.add_argument("--split", choices=("vista", "validation"), default="validation")
    main(parser.parse_args())
