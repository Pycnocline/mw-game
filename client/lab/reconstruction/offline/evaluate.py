"""在独立验证集或八个验收景观上，同帧对照两种现有算法与离线网络。"""

import argparse
import json
import math
from pathlib import Path
import struct
import zlib

import numpy as np

from dataset import SCENES, VISTAS, clips
from network import Model
from temporal import render


METHODS = ("model", "own", "general")


def _smooth(image):
    # 11×11 的可分离高斯核，标准差 1.5，边缘用反射延拓。
    kernel = np.exp(-0.5 * (np.arange(-5, 6) / 1.5) ** 2)
    kernel /= kernel.sum()
    h, w = image.shape
    cols = np.pad(image, ((0, 0), (5, 5)), mode="reflect")
    rows = np.pad(sum(k * cols[:, i:i+w] for i, k in enumerate(kernel)),
                  ((5, 5), (0, 0)), mode="reflect")
    return sum(k * rows[i:i+h] for i, k in enumerate(kernel))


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
    result = dict(psnr_db=-10 * math.log10(max(mse, 1e-12)),
                  ssim=ssim(rgb, reference), temporal_mae=None)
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
    file.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
                     + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


def measure(clip, model, images=None):
    """按时间顺序重建同一段。任一帧缺对照就停用该段相应的对照分数。"""
    frames = clip.meta["frames"]
    missing = [name for name in METHODS[1:]
               if any(not (clip.root / f"{i:04d}" / f"{name}.rgba16f").is_file()
                      for i in range(len(frames)))]
    scores = {k: [] for k in METHODS}
    previous = None
    errors = {}
    for i, meta in enumerate(frames):
        if meta["reset"]:
            previous, errors = None, {}
        frame = clip.inputs(i)
        predicted = render(model, frame, previous)
        previous = frame, predicted
        target = clip.target(i)
        panels = [target]
        for name in METHODS:
            if name in missing:
                continue
            rgb = predicted if name == "model" else clip.target(i, name)
            result, errors[name] = metrics(rgb, target, errors.get(name))
            scores[name].append(result)
            panels.append(rgb)
        if images:
            _picture(images / f"{clip.label}-{i:04d}.png", panels)
    return dict(clip=clip.label, path=clip.meta["path"], frames=len(frames),
                transitions=sum(not f["reset"] for f in frames), missing_baselines=missing,
                scores={k: _mean(rows) for k, rows in scores.items()})


def evaluate(root, weights, split="validation", images=None):
    """缺景观、缺对照、没有连续帧时分别标记，输出已有序列的实测数据。"""
    if split not in ("validation", "vista"):
        raise ValueError("只能在独立验证或验收序列上评测")
    sequences = clips(root, split)
    model, training = Model.load(weights)
    if images:
        images.mkdir(parents=True, exist_ok=False)
    rows = [measure(c, model, images) for c in sequences]
    paths = ("walk", "still") if split == "vista" else ("walk",)
    scenes = VISTAS if split == "vista" else SCENES
    found = {(c.meta["scene"], c.meta["path"]) for c in sequences}
    missing = [f"{s}/{p}" for s in scenes for p in paths if (s, p) not in found]
    short = [r["clip"] for r in rows if not r["transitions"]]
    unpaired = [r["clip"] for r in rows if r["missing_baselines"]]
    means = {}
    for path in (*paths, "all"):
        selected = [r for r in rows if r["path"] == path or path == "all"]
        means[path] = {m: _mean([r["scores"][m] for r in selected]) for m in METHODS}
        if any(not r["transitions"] for r in selected):
            for score in means[path].values():
                if score:
                    score["temporal_mae"] = None
    return dict(split=split, **sequences[0].source,
                training=training, model_file_bytes=weights.stat().st_size, gpu_ms=None, gpu_bytes=None,
                missing_sequences=missing, insufficient_frames=short, unpaired_baselines=unpaired,
                complete_vista_comparison=split == "vista" and not (missing or short or unpaired),
                sequences=rows, mean_over_available_sequences=means)


def main():
    """输出可保存的评测报告。"""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("data", type=Path)
    parser.add_argument("weights", type=Path)
    parser.add_argument("--split", choices=["validation", "vista"], default="validation")
    parser.add_argument("--images", type=Path, help="逐帧拼图写入新目录")
    args = parser.parse_args()
    report = evaluate(args.data, args.weights, args.split, args.images)
    print(json.dumps(report, indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
