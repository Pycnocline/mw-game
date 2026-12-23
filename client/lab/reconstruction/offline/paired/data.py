"""两个模型使用同一份训练清单。通用超分只能作为修正网络的输入。"""

from pathlib import Path
import hashlib
import numpy as np
from dataset import SCENES, clips, _read, shown

TRAIN = {5300, 5301, 5302, 5303, 5312, 5313, 5314, 5315}
VALIDATION = {5400, 5402, 5412, 5414}
PLANS = {
    "train": (TRAIN, [464, 256]),
    "validation": (VALIDATION, [464, 256]),
    "vista": (None, [464, 256]),
    "hold": ({5602, 5614}, [512, 288]),
    "confirm": ({5700, 5702, 5712, 5714}, [576, 320]),
}
STRESS = {5303, 5314, 5315, 5402, 5414}


def sha(path):
    """记录冻结权重的文件摘要。"""
    with Path(path).open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def groups(root, split):
    """限制每组的种子、场景、采样和标志。常速复核单独存放。"""
    if split not in PLANS:
        raise ValueError("未知拆分")
    allowed, size = PLANS[split]
    if split in ("hold", "confirm"):
        split = "validation"
    samples = clips(root, split)
    if split == "vista":
        if not (
            len(samples) == 16
            and all(len(c.meta["frames"]) == 32 and c.meta["reference_spp"] == 4 for c in samples)
        ):
            raise ValueError("八景不完整")
    else:
        train = split == "train"
        required = {(seed, s) for seed in allowed for s in SCENES}
        for clip in samples:
            manifest = clip.meta
            seed = manifest["seed"] % (1 << 61)
            extra = seed in {5312, 5313, 5314, 5315, 5412, 5414, 5614, 5712, 5714}
            frames, spp = (32, 4) if train else (24, 16)
            route = "--stress" if seed in STRESS else "--motion"
            args = [split, "all", str(seed), "%dx%d" % tuple(size), str(frames), str(spp), route]
            if train:
                args.append("--paired")
            if extra:
                args.append("--extra")
            if (
                manifest.get("paired", False) is not train
                or manifest.get("extra", False) is not extra
                or (seed, manifest["scene"]) not in required
                or manifest["command"][2:] != args
                or len(manifest["frames"]) != frames
                or manifest["reference_spp"] != spp
                or manifest["path"] != ("still" if seed % 4 == 0 else "walk")
            ):
                raise ValueError("采样参数不符 " + clip.label)
            required.remove((seed, manifest["scene"]))
        if required:
            raise ValueError("采集不完整")
    for c in samples:
        if c.meta["dirty"] is not False or c.meta["display"] != size:
            raise ValueError("须使用干净检出和指定分辨率")
        for i in range(len(c.meta["frames"])):
            d = c.root / f"{i:04d}"
            if not (d / "general.rgba16f").is_file() or (d / "own.rgba16f").exists() != (
                split != "train"
            ):
                raise ValueError("输入缺失或隔离失败")
    return samples


def base_input(c, index):
    """仅供甲输入，训练时不能走目标读取路径。"""
    if c.meta["split"] == "train" and c.meta.get("paired") is not True:
        raise ValueError("未请求通用输入")
    frame = c.root / f"{index:04d}" / "general.rgba16f"
    value = _read(frame, c.meta["display"], "<f2", 4)
    return shown(value, c.meta["frames"][index]["exposure"])


def combine(frame, fields, base):
    """修正分支才构造额外五通道，深度按本帧抖动取样。"""
    if base is None:
        return fields
    h, w = frame.depth.shape
    jx, jy = frame.info["jitter"]
    xx = np.clip(((np.arange(w * 2) + 0.5) * 0.5 + jx).astype(int), 0, w - 1)
    yy = np.clip(((np.arange(h * 2) + 0.5) * 0.5 + jy).astype(int), 0, h - 1)
    # 归一化对数深度和局部相对深度突变。
    near, far = frame.info["near"], frame.info["far"]
    depth = np.log2(far / (near + (1 - frame.depth) * (far - near)))
    padded = np.pad(depth, 1, "edge")
    gap = np.maximum.reduce(
        [np.abs(depth - padded[j : j + h, i : i + w]) for j, i in ((0, 1), (2, 1), (1, 0), (1, 2))]
    )
    idx = np.ix_(yy, xx)
    return np.dstack(
        (fields, base, depth[idx] / np.float32(np.log2(far / near)), np.minimum(1, gap[idx]))
    ).astype("f")


def fingerprints(data):
    """按文件原始字节和相机姿态分别查重。允许同一组内出现静止重复帧。"""
    color, reference, cameras = set(), set(), set()
    for clip in data:
        for i, m in enumerate(clip.meta["frames"]):
            folder = clip.root / f"{i:04d}"
            color.add(sha(folder / "color.rgba16f"))
            reference.add(sha(folder / "reference.rgb32f"))
            cameras.add(tuple(m["eye"] + m["forward"] + m["up"]))
    return color, reference, cameras


def audit(training, sets):
    """冻结后检查评测组是否含相同训练输入、参考或机位。近似画面仍须人工复核。"""
    result = {}
    for name, clips_in_set in sets.items():
        actual = fingerprints(clips_in_set)
        overlaps = [len(a & b) for a, b in zip(training, actual)]
        if any(overlaps):
            raise ValueError(f"{name} 与训练组有重合，颜色、参考、机位分别为 {overlaps}")
        result[name] = dict(unique=list(map(len, actual)), overlap=overlaps)
    return result
