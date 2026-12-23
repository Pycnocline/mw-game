"""对两条路径使用相同的固定二维采样位置，预计算时序输入。"""

from multiprocessing import get_context
import numpy as np
from motion import History
from still import Still
from .data import combine, base_input


def _prepare(job):
    clip, root = job
    m = clip.meta
    if m["split"] != "train" or not m.get("paired"):
        raise ValueError("训练专用")
    fixed = m["path"] == "still"
    a = Still() if fixed else History(2)
    b = Still() if fixed else History(4)
    rng = np.random.default_rng(2687 + m["seed"])
    # 走动的第 0 帧走固定分支，运动窗口从第 0 帧开始预热。
    first = 1 if fixed else 2
    paths = [root / lane / (clip.label + ".npy") for lane in ("a", "b")]
    count = 24
    batch = [
        np.lib.format.open_memmap(
            file, mode="w+", dtype="f2", shape=((len(m["frames"]) - first) * count, 2, 32, 32, ch)
        )
        for file, ch in zip(paths, (32, 27))
    ]
    width, height = m["display"]
    bounds = [height - 32 + 1, width - 32 + 1]
    for i in range(len(m["frames"])):
        frame = clip.inputs(i)
        guide = b(frame)
        x = combine(frame, guide if fixed else a(frame), base_input(clip, i))
        ref = clip.target(i)
        now = [np.dstack((v, ref)) for v in (x, guide)]
        if i >= first:
            n = (i - first) * count
            for k, (y, z) in enumerate(rng.integers([0, 0], bounds, size=(count, 2))):
                for buf, old, new in zip(batch, prev, now):
                    buf[n + k, 0] = old[y : y + 32, z : z + 32]
                    buf[n + k, 1] = new[y : y + 32, z : z + 32]
        prev = now
    for v in batch:
        v.flush()
    # 双方只允许历史候选和额外输入不同。固定机位共享完整的 24 通道。
    for fields in [slice(-3, None), slice(0, 24 if fixed else 3), slice(12, 16)]:
        if not np.array_equal(batch[0][..., fields], batch[1][..., fields]):
            raise ValueError("两路输入或监督目标不一致")
    print(clip.label, len(batch[0]), flush=True)


def generate(train, root, jobs):
    """同一进程裁两路的同一对连续帧，按序列并行。"""
    for lane in ("a", "b"):
        (root / lane).mkdir()
    with get_context("spawn").Pool(jobs) as workers:
        workers.map(
            _prepare, [(c, root) for c in sorted(train, key=lambda c: c.meta["path"])], chunksize=1
        )
