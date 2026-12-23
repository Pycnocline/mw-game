"""按相机姿态选择历史表示。推理不读取清单里的场景名、种子或机位标签。"""

from copy import deepcopy

import numpy as np
import torch

from motion import History
from still import Still


class Reconstruction:
    """每段新建一个实例。首帧只由当前输入重建，收到重置信号立即清空。"""

    def __init__(self, networks):
        self.net = networks
        self._reset()

    def _reset(self):
        self.still = Still()
        self.motion = History(16)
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
    def __call__(self, frame):
        """只接收低分输入与引导通道，按顺序调用。"""
        m = frame.info
        if m["reset"] or (
            self.last
            and (
                frame.display != self.last.display
                or any(m[k] != self.last.info[k] for k in ("near", "far"))
            )
        ):
            self._reset()
        if self.last:
            same = all(m[k] == self.last.info[k] for k in ("eye", "forward", "up"))
            self.ratio = m["exposure"] / self.last.info["exposure"]
            if same != self.fixed:
                self.age = 0
                if same:
                    self.still = Still()
                    self.still(self.last)
                    self.age = 1
                    self.motion = History(16)
                else:
                    self.motion = History(16)
                    # 预热几何采样，切换后不沿用静止滤波器的同屏颜色。
                    self.motion(self.last)
                    self.still = Still()
                self.fixed = same
        x = (self.still if self.fixed else self.motion)(frame)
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
