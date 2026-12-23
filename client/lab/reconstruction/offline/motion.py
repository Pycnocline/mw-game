"""按后向运动沿原始低分网格采样，生成走动滤波器的 24 通道特征。"""

import ctypes as ct
from functools import cache
from pathlib import Path

import numpy as np


@cache
def _gather(sparse=False):
    """按需加载同目录的本机采样器，其他离线工具无需加载它。"""
    lib = ct.CDLL(str(Path(__file__).resolve().with_name("_motion.so")))
    gather = lib.gather_sparse if sparse else lib.gather
    array = np.ctypeslib.ndpointer
    flags = ("C_CONTIGUOUS", "ALIGNED")
    gather.argtypes = [
        ct.c_int, ct.c_int, ct.c_int,
        array(dtype=np.uintp, ndim=1, flags=flags),
        array(dtype=np.float32, ndim=2, flags=flags),
        array(dtype=np.float32, ndim=3, flags=(*flags, "WRITEABLE")),
    ]
    gather.restype = ct.c_int
    return gather


def _array(values, shape, name):
    """先核对每个来源的形状，避免合并后通道数正确但含义错位。"""
    data = np.asarray(values)
    if data.shape != shape or data.dtype.kind not in "fiu" or not np.isfinite(data).all():
        raise ValueError(f"{name} 的尺寸、类型或数值错误")
    return data


def _pack(frame):
    w, h = frame.display
    if any(type(v) is not int or not 4 <= v <= 8192 or v % 2 for v in (w, h)):
        raise ValueError("显示宽高须为 4 至 8192 的偶数")
    m = frame.info
    if type(m["reset"]) is not bool:
        raise ValueError("重置标记须为布尔值")
    camera = tuple(tuple(_array(m[k], (3,), k)) for k in ("eye", "forward", "up"))
    jitter = _array(m["jitter"], (2,), "抖动")
    if jitter.min() < -0.5 or jitter.max() > 0.5:
        raise ValueError("抖动超出绘制像素")
    matrix = _array(m["reprojection"], (16,), "重投影矩阵").astype(np.float32)
    near, far, exposure = m["near"], m["far"], m["exposure"]
    params = _array([near, far, exposure], (3,), "裁剪面与曝光").astype(np.float32)
    if not (0 < params[0] < params[1] and params[2] > 0):
        raise ValueError("裁剪面顺序或曝光错误")

    size = (h // 2, w // 2)
    rgb = _array(frame.rgb, (*size, 3), "颜色")
    depth = _array(frame.depth, size, "深度")
    motion = _array(frame.motion, (*size, 2), "运动")
    reactive = _array(frame.reactive, size, "反应遮罩")
    if any(x.min() < 0 or x.max() > 1 for x in (rgb, depth, reactive)):
        raise ValueError("颜色、深度与反应遮罩须在 [0,1] 内")
    # 导出格式以半精度保存运动，过大的位移会在本机计算坐标时溢出。
    if motion.min() < -65504 or motion.max() > 65504:
        raise ValueError("运动超出输入格式的范围")

    linear = near * far / (near + (1 - depth) * (far - near))
    linear[depth >= 1] = 2 * far
    pixels = np.ascontiguousarray(np.dstack([rgb, linear, motion, reactive]), np.float32)
    if not np.isfinite(pixels).all() or pixels[..., 3].min() <= 0:
        raise ValueError("线性深度超出单精度范围")
    return pixels, (*jitter, *matrix[3::4], *params), camera


def _checked(frame):
    try:
        with np.errstate(over="raise", invalid="raise", divide="raise"):
            return _pack(frame)
    except (KeyError, TypeError, FloatingPointError, OverflowError) as exc:
        raise ValueError("低分输入或机位参数无效") from exc


class History:
    """窗口含当前帧。稀疏模式对当前及前一帧取四点，更早的帧只取最近一点。"""

    def __init__(self, length=8, sparse=False):
        if type(length) is not int or not 1 <= length <= 32:
            raise ValueError("只允许 1 到 32 帧的缓存")
        if type(sparse) is not bool:
            raise ValueError("稀疏采样开关须为布尔值")
        self._length = length
        self._sparse = sparse
        self._frames = ()

    def prime(self, frame):
        """用上一帧的低分输入替换历史。切换到运动机位时不重复计算上一帧输出。"""
        pixels, params, camera = _checked(frame)
        self._frames = ((pixels, (*params, False), camera),)

    def __call__(self, frame):
        """按时间顺序输入 dataset.Inputs，返回显示网格上的四路颜色和采样统计。"""
        pixels, params, camera = _checked(frame)
        previous = () if frame.info["reset"] else self._frames
        if previous and previous[0][0].shape != pixels.shape:
            raise ValueError("分辨率变化需要重置历史")
        moving = bool(previous) and camera != previous[0][2]
        # 局部元组持有全部输入缓冲，直到本机调用结束。失败时不改变历史。
        frames = ((pixels, (*params, moving), camera),) + previous[:self._length - 1]
        poses = np.array([entry[1] for entry in frames], np.float32)
        if poses.shape != (len(frames), 10) or not np.isfinite(poses).all():
            raise ValueError("矩阵或曝光超出单精度范围")
        ptrs = np.array([entry[0].ctypes.data for entry in frames], np.uintp)
        h, w, _ = pixels.shape
        out = np.empty((2 * h, 2 * w, 24), np.float32)
        if _gather(self._sparse)(w, h, len(frames), ptrs, poses, out) != 0:
            raise MemoryError("低分历史临时缓冲分配失败")
        if not np.isfinite(out).all():
            raise ValueError("累积结果出现非有限数")
        self._frames = frames
        return out
