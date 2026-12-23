"""读第 1 版序列。低分输入与监督目标、对照画面分开加载。"""

from dataclasses import dataclass
import json
import math
from pathlib import Path

import numpy as np


PROVENANCE = ("engine", "dirty", "render", "display", "reference_spp", "device")
SCENES = ("meadow", "rain", "workshop", "turn")
VISTAS = (
    "lamp-room",
    "lantern-pond",
    "golden-village",
    "red-headland",
    "rain-valley",
    "dawn-meadow",
    "misty-river",
    "moon-cove",
)


def _pose(frame):
    return frame["eye"], frame["forward"], frame["up"]


def _check_camera(frames, path):
    # 导出器按剩余帧数求时刻，走动末帧比静止末帧早 65 帧。
    offset = 65 if path == "walk" else 0
    for i, frame in enumerate(frames):
        expected = -(len(frames) - 1 - i + offset) / 60
        if not math.isclose(frame["seconds"], expected, rel_tol=1e-7, abs_tol=1e-7):
            raise ValueError("验收时刻与机位路径不符")
        if path == "still" and _pose(frame) != _pose(frames[0]):
            raise ValueError("静止序列机位变化")
    if path == "walk" and frames[0]["eye"] == frames[-1]["eye"]:
        raise ValueError("走动序列首末帧没有位移")


def _check(meta, folder):
    split, scene, path, seed = (meta[k] for k in ("split", "scene", "path", "seed"))
    if meta["version"] != 1 or meta["linear"] is not True or not meta["engine"]:
        raise ValueError("需要带引擎版本的第 1 版线性画面")
    if type(seed) is not int or not 0 <= seed < 2**64:
        raise ValueError("种子越界")
    if split == "vista":
        if scene not in VISTAS or path not in ("walk", "still") or seed != 1:
            raise ValueError("验收景观、机位或种子错误")
    elif split in ("train", "validation") and scene in SCENES and path in ("walk", "still"):
        if path == "still" and any(_pose(f) != _pose(meta["frames"][0]) for f in meta["frames"]):
            raise ValueError("静止机位发生变动")
        tag = (4 if split == "validation" else 0) + SCENES.index(scene)
        if seed >> 61 != tag:
            raise ValueError("种子与场景或数据集不符")
    else:
        raise ValueError("场景或机位不属于这个数据集")
    if folder.parts[-3:] != (split, scene, f"{seed}-{path}"):
        raise ValueError("目录和清单不符")
    if meta["reference_spp"] not in (4, 16):
        raise ValueError("需要 4 或 16 个采样点的参考画面")
    for size in (meta["render"], meta["display"]):
        if len(size) != 2 or any(type(v) is not int or v < 1 for v in size):
            raise ValueError("画面尺寸错误")
    if [2 * v for v in meta["render"]] != meta["display"]:
        raise ValueError("第 1 版需要双倍放大")
    if not meta["frames"] or meta["frames"][0]["reset"] is not True:
        raise ValueError("序列须有首帧且重置历史")
    first = meta["frames"][0]
    if (
        len(meta["frames"]) < 2
        or first["exposure"] != 1
        or any(f["reset"] for f in meta["frames"][1:])
    ):
        raise ValueError("需要从曝光 1 起始的完整连续序列，中间不得重置")
    if split == "vista":
        _check_camera(meta["frames"], path)
    for i, f in enumerate(meta["frames"]):
        if any(len(v) != 3 or not all(map(math.isfinite, v)) for v in _pose(f)):
            raise ValueError("机位向量无效")
        if not 0 < f["fovy"] < math.pi or any(f[k] != first[k] for k in ("near", "far", "fovy")):
            raise ValueError("裁剪面及视角必须固定")
        if f["index"] != i or type(f["reset"]) is not bool:
            raise ValueError("帧号或重置标记错误")
        if len(f["jitter"]) != 2 or not all(abs(v) <= 0.5 for v in f["jitter"]):
            raise ValueError("抖动超出绘制像素")
        if len(f["reprojection"]) != 16 or not all(map(math.isfinite, f["reprojection"])):
            raise ValueError("重投影矩阵错误")
        if not (0 < f["near"] < f["far"] < math.inf and 0 < f["exposure"] < math.inf):
            raise ValueError("裁剪面或曝光错误")


def _read(file, size, dtype, channels=1):
    w, h = size
    if file.stat().st_size != w * h * channels * np.dtype(dtype).itemsize:
        raise ValueError(f"{file} 长度与尺寸或通道不符")
    data = np.fromfile(file, dtype=dtype).reshape(h, w, channels)
    data = data[..., 0] if channels == 1 else data[..., :3]
    if not np.isfinite(data).all():
        raise ValueError(f"{file} 有非有限数")
    return data.astype(np.float32, copy=False)


def shown(rgb, exposure):
    """将所有方法的线性亮度按同一个输入曝光映射到 [0,1]。"""
    x = np.maximum(rgb, 0) * exposure
    return (x / (1 + x)) ** (1 / 2.2)


@dataclass
class Inputs:
    """网络可用的当前帧，不含参考或其他方法的输出。"""

    display: list
    info: dict
    rgb: np.ndarray
    depth: np.ndarray
    motion: np.ndarray
    reactive: np.ndarray


@dataclass
class Clip:
    """一段完整序列，序列间不继承历史。"""

    root: Path
    meta: dict

    @property
    def source(self):
        """记录生成输入的引擎与渲染设置。"""
        return {key: self.meta[key] for key in PROVENANCE}

    @property
    def label(self):
        """同一拆分内唯一的场景名、种子和机位。"""
        m = self.meta
        return f"{m['scene']}-{m['seed']}-{m['path']}"

    def inputs(self, i):
        """仅取输入，调整表示但保留深度与运动的引擎约定。"""
        p, size = self.root / f"{i:04d}", self.meta["render"]
        f = self.meta["frames"][i]
        depth = _read(p / "depth.f32", size, "<f4")
        if depth.min() < 0 or depth.max() > 1:
            raise ValueError(f"{p} 深度越界")
        color = _read(p / "color.rgba16f", size, "<f2", 4)
        return Inputs(
            self.meta["display"],
            f,
            shown(color, f["exposure"]),
            depth,
            _read(p / "motion.rg16f", size, "<f2", 2),
            _read(p / "reactive.r8", size, "u1") / 255,
        )

    def target(self, i, name="reference"):
        """训练只取高采样参考。两种现有算法只允许在评测时加载。"""
        p = self.root / f"{i:04d}"
        if name == "reference":
            color = _read(p / "reference.rgb32f", self.meta["display"], "<f4", 3)
        elif self.meta["split"] != "train" and name in ("own", "general"):
            color = _read(p / f"{name}.rgba16f", self.meta["display"], "<f2", 4)
        else:
            raise ValueError("训练序列禁止读取对照")
        return shown(color, self.meta["frames"][i]["exposure"])


def clips(root, split):
    """检查拆分、种子空间和帧序。一次实验固定分辨率与引擎提交。"""
    result = {}
    for file in sorted(root.resolve().rglob("manifest.json")):
        if file.parent.parts[-3:-2] != (split,):
            continue
        meta = json.loads(file.read_text(encoding="utf-8"))
        try:
            _check(meta, file.parent)
        except (KeyError, ValueError, TypeError) as error:
            raise ValueError(f"{file} 清单错误，{error}") from error
        clip = Clip(file.parent, meta)
        if clip.label in result:
            raise ValueError(f"重复序列 {clip.label}")
        result[clip.label] = clip
    if not result:
        raise ValueError(f"{root} 没有 {split} 序列")
    items = sorted(result.values(), key=lambda c: c.label)
    for key in PROVENANCE:
        if any(c.meta[key] != items[0].meta[key] for c in items):
            raise ValueError(f"{key} 不一致，须分开测量")
    if split == "vista":
        endings = {}
        for clip in items:
            scene, frames = clip.meta["scene"], clip.meta["frames"]
            signature = len(frames), _pose(frames[-1])
            if endings.setdefault(scene, signature) != signature:
                raise ValueError(f"{scene} 静止和走动的帧数或末帧机位不一致")
    return items
