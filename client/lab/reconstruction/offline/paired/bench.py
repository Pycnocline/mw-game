"""在八段走动验证序列上对比本机采样器的 CPU 耗时，不含网络、文件读写或显卡耗时。"""

import argparse
import json
from pathlib import Path
from statistics import median
from time import perf_counter

from .data import groups
from motion import History


# 依次轮换三个方案的测量顺序，减小固定顺序下缓存和频率变化的影响。
WINDOWS = {"long": (16, False), "short": (4, False), "mix": (12, True)}
WARMUP = 16
MEASURE = 8


def measure(frames, name):
    """每段先独立预热 16 帧，再取后 8 帧的每帧毫秒数。"""
    length, sparse = WINDOWS[name]
    history = History(length, sparse=sparse)
    for frame in frames[:WARMUP]:
        history(frame)
    start = perf_counter()
    for frame in frames[WARMUP:]:
        history(frame)
    return (perf_counter() - start) * 1000 / MEASURE


def main():
    """逐段报告三种窗口的耗时，并以同一段的长窗耗时除以混合窗耗时后取中位数。"""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="包含 validation 的采集根目录")
    parser.add_argument("--report", type=Path, help="另存逐段计时和汇总，文件须不存在")
    args = parser.parse_args()
    if args.report and args.report.exists():
        raise FileExistsError(args.report)

    data = [c for c in groups(args.root, "validation") if c.meta["path"] == "walk"]
    names = tuple(WINDOWS)
    results = {}
    for i, clip in enumerate(data):
        frames = [clip.inputs(j) for j in range(WARMUP + MEASURE)]
        first = i % len(names)
        order = names[first:] + names[:first]
        result = {name: measure(frames, name) for name in order}
        results[clip.label] = result
        print(clip.label, result, flush=True)

    durations = {k: median(row[k] for row in results.values()) for k in names}
    factor = median(row["long"] / row["mix"] for row in results.values())
    print("每帧毫秒数中位数", durations)
    print("长窗相对混合窗的配对耗时比中位数", factor)
    if args.report:
        report = dict(
            source=data[0].source,
            warmup_frames=WARMUP,
            measured_frames=MEASURE,
            sequences_ms=results,
            median_ms=durations,
            median_ratio=factor,
        )
        with args.report.open("x", encoding="utf-8") as file:
            json.dump(report, file, ensure_ascii=False, indent=2, allow_nan=False)


if __name__ == "__main__":
    main()
