"""固定机位的逐像素采样。历史只由低分输入构建。"""

import ctypes as ct
from copy import deepcopy
from pathlib import Path

import numpy as np

_step = ct.CDLL(str(Path(__file__).resolve().with_name("_still.so"))).step
_buffer = np.ctypeslib.ndpointer(
    dtype=np.float32, ndim=3, flags=("C_CONTIGUOUS", "ALIGNED", "WRITEABLE")
)
_step.argtypes = [ct.c_int] * 2 + [ct.c_float] * 3 + [_buffer] * 3 + [ct.c_bool]
_step.restype = None


class Still:
    """颜色平均与采样统计共用 12 个状态值。训练滤波器时保留全部样本。"""

    def __init__(self, reject=True):
        self.reject = reject
        self._last = None
        self._state = None

    def __call__(self, frame):
        w, h = frame.display
        m = frame.info
        jx, jy = m["jitter"]
        if not all(type(v) is int and 4 <= v <= 8192 and v % 2 == 0 for v in (w, h)):
            raise ValueError("不支持的画幅")
        if not (abs(jx) <= 0.5 and abs(jy) <= 0.5 and 0 < m["exposure"] < 1e8):
            raise ValueError("抖动或曝光无效")
        shape = (h // 2, w // 2)
        for a, dims in [
            (frame.rgb, (*shape, 3)),
            (frame.motion, (*shape, 2)),
            (frame.reactive, shape),
        ]:
            if a.shape != dims or a.dtype.kind not in "fiu" or not np.isfinite(a).all():
                raise ValueError("输入尺寸或数值错误")
        if (
            frame.rgb.min() < 0
            or frame.rgb.max() > 1
            or frame.reactive.min() < 0
            or frame.reactive.max() > 1
        ):
            raise ValueError("输入颜色和反应遮罩应在零到一之间")
        pixels = np.ascontiguousarray(
            np.dstack((frame.rgb, frame.motion, frame.reactive)), np.float32
        )
        if not np.isfinite(pixels).all():
            raise ValueError("输入通道超出单精度范围")
        if (
            self._last is None
            or m["reset"]
            or self._state.shape != (h, w, 12)
            or any(m[k] != self._last[k] for k in ("eye", "forward", "up", "near", "far"))
        ):
            self._state = np.zeros((h, w, 12), np.float32)
            ratio = 1.0
        else:
            ratio = m["exposure"] / self._last["exposure"]
        self._last = deepcopy(m)
        out = np.empty((h, w, 24), np.float32)
        _step(
            w // 2,
            h // 2,
            jx,
            jy,
            ratio,
            pixels,
            self._state,
            out,
            self.reject,
        )
        u = ((np.arange(w, dtype="f") + 0.5) * 0.5 + np.float32(jx)).astype(int).clip(0, w // 2 - 1)
        v = ((np.arange(h, dtype="f") + 0.5) * 0.5 + np.float32(jy)).astype(int).clip(0, h // 2 - 1)
        out[..., 3:6] = frame.rgb[v[:, None], u[None, :]]
        if not np.isfinite(out).all() or not np.isfinite(self._state).all():
            self._last = None
            raise ValueError("输出包含非有限值")
        return out
