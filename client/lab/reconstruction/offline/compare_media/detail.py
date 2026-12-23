"""在八位 RGB 对照图上复核木纹梯度和画面变化处的旧色残留。"""

import hashlib
from io import BytesIO
from pathlib import Path

import numpy as np


SCENES = (
    "lamp-room", "lantern-pond", "golden-village", "red-headland",
    "rain-valley", "dawn-meadow", "misty-river", "moon-cove",
)
METHODS = ("A", "B", "own", "general")
PATHS = ("still", "walk")
W, H, FRAMES = 464, 256, 32
# 在旧版高采样参考图上固定的两处暗室木墙。右边界、下边界不含在窗口内。
ROIS = ((12, 62, 103, 168), (398, 85, 453, 171))
EDGE = 4
CHANGE = 0.03


class Panels:
    """每次读取五列原始像素，防止生成图表和短片时换用了其他批次。"""

    def __init__(self, root):
        self.root = Path(root)
        self.digests = {}

    def read(self, scene, path, frame):
        """按参考、甲、乙、自研、通用的固定顺序分列，不缩放或转换色彩。"""
        from PIL import Image

        name = self.root / f"{scene}-1-{path}-{frame:04d}.png"
        raw = name.read_bytes()
        digest = hashlib.sha256(raw).digest()
        if self.digests.setdefault(name, digest) != digest:
            raise ValueError(f"复核过程中画面发生变化 {name}")
        with Image.open(BytesIO(raw), formats=["PNG"]) as im:
            # PNG 头部第 25 个字节是位深。解码器可能把 16 位图也报告为 RGB。
            if (raw[24] != 8 or im.mode != "RGB" or im.size != (5 * W, H)
                    or im.is_animated or "transparency" in im.info):
                raise ValueError(f"需要八位 RGB 五列同帧图 {name}")
            return np.asarray(im).reshape(H, 5, W, 3).transpose(1, 0, 2, 3)


class Wood:
    """统计全部相邻梯度，以及参考图中强边缘的同向梯度保留量。"""

    def __init__(self):
        self.edges = self.strong = 0
        self.strength = 0.0
        self.error = np.zeros(len(METHODS))
        self.kept = np.zeros(len(METHODS))

    def add(self, panels):
        """两处木墙的横向和纵向都计入，不让反向梯度或过锐边缘抵消模糊。"""
        for x0, y0, x1, y1 in ROIS:
            y = panels[:, y0:y1, x0:x1] @ np.array([0.2126, 0.7152, 0.0722])
            for axis in (1, 2):
                d = np.diff(y, axis=axis).reshape(5, -1)
                ref = d[0]
                strong = np.abs(ref) >= EDGE
                selected = np.abs(ref[strong])
                aligned = d[1:, strong] * np.sign(ref[strong])
                self.edges += len(ref)
                self.error += np.abs(d[1:] - ref).sum(axis=1) / 255
                self.strong += len(selected)
                self.strength += selected.sum()
                self.kept += np.clip(aligned, 0, selected).sum(axis=1)

    def report(self):
        """返回范围归一化的平均梯度绝对误差与保留率。"""
        if not self.strength:
            raise ValueError("木纹参考图没有达到阈值的边缘")
        methods = {}
        for i, key in enumerate(METHODS):
            methods[key] = dict(
                gradient_mae=self.error[i] / self.edges,
                retention=min(1.0, self.kept[i] / self.strength),
            )
        return dict(all_edges=self.edges, strong_edges=self.strong, methods=methods)


class Motion:
    """只在参考颜色发生变化的像素上估计旧颜色残留，作为拖影筛查。"""

    def __init__(self):
        self.pixels = 0
        self.energy = 0.0
        self.old = np.zeros(len(METHODS))
        self.error = np.zeros(len(METHODS))

    def add(self, panels, previous):
        """按参考变化的平方长度加权，限制每个像素的投影系数在零到一。"""
        ref = panels[0]
        # 转有符号数再求差，避免八位减法环绕。
        delta = previous.astype(np.int16) - ref
        mask = np.abs(delta).sum(axis=2, dtype=np.int16) > (3 * 255 * CHANGE)
        older = delta[mask].astype(np.float32)
        err = panels[1:, mask].astype(np.float32) - ref[mask]
        energy = np.einsum("ni,ni->n", older, older)
        projection = np.einsum("mni,ni->mn", err, older)
        self.pixels += len(older)
        self.energy += energy.sum(dtype=np.float64)
        self.old += np.clip(projection, 0, energy).sum(axis=1, dtype=np.float64)
        self.error += np.abs(err).sum(axis=(1, 2), dtype=np.float64) / (3 * 255)

    def merge(self, segment):
        """跨片段合并分子和分母，不跨片段计算差分。"""
        self.pixels += segment.pixels
        self.energy += segment.energy
        self.old += segment.old
        self.error += segment.error

    def report(self):
        """没有变化像素时两项都记为空。"""
        methods = {}
        for i, key in enumerate(METHODS):
            methods[key] = dict(
                old_fraction=self.old[i] / self.energy if self.energy else None,
                changed_mae=self.error[i] / self.pixels if self.pixels else None,
            )
        return dict(changed_pixels=self.pixels, methods=methods)


def audit(source):
    """完整读取八景，按静止、走动分组，每段独立重置历史。"""
    stats = dict(
        panels=["reference", *METHODS], bit_depth=8, width=W, height=H,
        wood_boxes_xyxy=ROIS, edge_threshold=EDGE / 255, change_threshold=CHANGE,
        frames_per_clip=FRAMES, frames_total=len(PATHS) * len(SCENES) * FRAMES,
        wood={}, motion={},
    )
    for path in PATHS:
        wood, total, clips = Wood(), Motion(), {}
        for scene in SCENES:
            segment = Motion()
            previous = None
            for frame in range(FRAMES):
                panels = source.read(scene, path, frame)
                if scene == "lamp-room":
                    wood.add(panels)
                if previous is not None:
                    segment.add(panels, previous)
                previous = panels[0].copy()
            total.merge(segment)
            clips[scene] = segment.report()
        stats["wood"][path] = wood.report()
        stats["motion"][path] = dict(all=total.report(), scenes=clips)
    return stats
