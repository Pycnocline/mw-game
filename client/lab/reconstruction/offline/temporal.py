"""按相机姿态选择历史表示。推理不读取清单里的场景名、种子或机位标签。"""

from copy import deepcopy

import numpy as np
import torch

from motion import History
from still import Still


class Reconstruction:
    """每段新建一个实例。首帧只由当前输入重建，收到重置信号立即清空。"""

    def __init__(self, networks, length=16, sparse=False):
        self.net = networks
        self._length = length
        self._sparse = sparse
        self._reset()

    def _reset(self):
        self.still = Still()
        self.motion = History(self._length, self._sparse)
        self.last = self.rgb = self.guides = None
        self.fixed = True
        self.age = 0

    def _walking(self, rgb, x):
        """移动时只在局部运动近零且没有明显颜色变化的位置短时融合。"""
        confidence = np.clip(1 - x[..., 14] * 19, 0, 1) * (1 - x[..., 15])
        if self.age and self.rgb is not None:
            ratio = self.ratio
            old = self.rgb
            if ratio != 1:
                base = old**2.2
                old = (base * ratio / (1 + base * (ratio - 1))) ** (1 / 2.2)
            delta = np.max(np.abs(old - rgb), axis=2)
            share = 0.68 * np.minimum(confidence, self.confidence) / (1 + (delta / 0.095) ** 2)
            rgb = rgb + (old - rgb) * share[..., None]
        self.confidence = confidence
        return rgb

    @torch.inference_mode()
    def __call__(self, frame, base=None):
        """按顺序提供低分输入与引导通道。仅显式实现 prepare 的模型可以使用额外输入。"""
        prepare = getattr(self.net, "prepare", None)
        if prepare is None and base is not None:
            raise ValueError("重建分支禁止输入通用图")
        if hasattr(self.net, "validate_base"):
            self.net.validate_base(frame, base)
        m = frame.info
        if m["reset"] or (
            self.last
            and (
                frame.display != self.last.display
                or any(m.get(k) != self.last.info.get(k) for k in ("near", "far", "fovy"))
            )
        ):
            self._reset()
        if self.last:
            same = all(m[k] == self.last.info[k] for k in ("eye", "forward", "up"))
            self.ratio = m["exposure"] / self.last.info["exposure"]
            if same != self.fixed:
                self.age = 0
                self.still = Still()
                self.motion = History(self._length, self._sparse)
                if same:
                    self.still(self.last)
                    self.age = 1
                else:
                    # 仅预热几何采样，不沿用静止滤波器的同屏颜色。
                    self.motion.prime(self.last)
                self.fixed = same
        x = (self.still if self.fixed else self.motion)(frame)
        if prepare is not None:
            x = prepare(frame, x, base)
        net = self.net.still if self.fixed else self.net.motion
        rgb = net(torch.from_numpy(x).permute(2, 0, 1)[None])[0].permute(1, 2, 0).numpy()
        if self.fixed and self.last:
            obs = np.dstack((rgb, x[..., 14:16], x[..., 18:20], x[..., :3]))
            rgb = self.net.gate(
                torch.from_numpy(obs),
                torch.from_numpy(self.rgb),
                self.guides,
                self.ratio,
                self.age,
            ).numpy()
        elif not self.fixed:
            rgb = self._walking(rgb, x)
        self.guides = torch.from_numpy(x[..., 14:16].copy())
        self.rgb = rgb.copy()
        self.age += 1
        self.last = deepcopy(frame)
        return rgb
