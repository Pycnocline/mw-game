"""性能基准的统计与回归判定。只处理数字，不启动进程、不读文件。

术语：一“轮”是一次进程启动测得的逐刻耗时。场景由固定种子生成，第 i 刻的工作量
在各轮完全相同，所以可以逐刻对齐：对每一刻取各轮最小值，得到“去噪曲线”。机器
干扰只会让某一刻变慢，不会变快，最小值因此去掉干扰，而场景自身的尖峰每轮都在，
会保留下来。P50、P99、均值都从去噪曲线取；P999 与最大值取自全部原始样本，噪声大，
只展示、不参与判定。
"""

import math
from itertools import combinations
from statistics import median

METRICS = ("mean", "p50", "p99")
NAMES = {"mean": "均值", "p50": "P50", "p99": "P99", "setup": "建场景", "allocs": "分配次数", "bytes": "分配字节"}
EXACT = ("allocs", "bytes")
# 相对变化低于下限不判，依据是同一提交重复运行的实测误差，见 docs/guides/scale-bench.md。
FLOOR = {"mean": 0.05, "p50": 0.05, "p99": 0.10, "setup": 0.20}
# 相对变化超过此值才能定为退化或变快，介于两者之间只标“变慢？”。换一个二进制，同样的指令
# 也会因代码摆放位置不同而快慢差几个百分点，这种差别每次都能复现，多测几批去不掉。
CONFIRM = {"mean": 0.10, "p50": 0.10, "p99": 0.10, "setup": 0.20}
# 绝对变化低于此值（纳秒）不判：几十纳秒的空转刻，相对变化没有意义。
MIN_DELTA_NS = {"mean": 2_000, "p50": 2_000, "p99": 2_000, "setup": 5_000_000}
EXACT_FLOOR = 0.01
MIN_EXACT_DELTA = {"allocs": 1.0, "bytes": 64.0}


def percentile(values, per_mille):
    """最近秩分位数，不插值。"""
    ordered = sorted(values)
    return ordered[max(math.ceil(len(ordered) * per_mille / 1000), 1) - 1]


def denoise(rounds):
    """逐刻取各轮最小值。各轮刻数必须相同。"""
    return [min(tick) for tick in zip(*rounds, strict=True)]


def metrics(ticks):
    return {
        "mean": sum(ticks) / len(ticks),
        "p50": percentile(ticks, 500),
        "p99": percentile(ticks, 990),
    }


def spread(rounds):
    """离散度：每次去掉一轮重算去噪指标，取相对全体结果的最大偏差。"""
    if len(rounds) < 2:
        return {m: None for m in METRICS}
    full = metrics(denoise(rounds))
    parts = [metrics(denoise(c)) for c in combinations(rounds, len(rounds) - 1)]
    return {m: max(abs(p[m] / full[m] - 1) for p in parts) if full[m] else 0.0 for m in METRICS}


def summarize(rounds):
    """一档的统计摘要（纳秒）。"""
    raw = [ns for r in rounds for ns in r]
    clean = metrics(denoise(rounds))
    return {
        "rounds": len(rounds),
        "ticks": len(rounds[0]),
        "median_ns": clean["p50"],
        "mean_ns": clean["mean"],
        "p99_ns": clean["p99"],
        "raw_p99_ns": percentile(raw, 990),
        "raw_p999_ns": percentile(raw, 999) if len(raw) >= 1000 else None,
        "max_ns": max(raw),
        "jitter_ns": median(abs(ns - median(t)) for t in zip(*rounds) for ns in t),
        "spread": spread(rounds),
    }


def guard(slow, fast, metric):
    """慢侧去噪后，与快侧“最差的两轮”相比仍慢多少倍。

    机器状态会让整轮偏快或偏慢（内存布局、邻居负载）。只拿快侧最好的几轮作比，会把
    碰巧抽中的快轮当成真实差距。这里让慢侧用全部轮次去噪（最有利于洗清自己），快侧
    任取两轮去噪并取其中最大的指标，仍然拉得开才算显著。两轮足以去掉零散的打断。
    """
    worst = max(metrics(denoise(pair))[metric] for pair in combinations(fast, 2))
    return metrics(denoise(slow))[metric] / max(worst, 1)


def judge_metric(name, metric, base, head):
    """比较两侧各轮的一个指标。verdict 为 same、slower、faster，或变化过线但不显著的
    maybe-slower、maybe-faster。"""
    old, new = metrics(denoise(base))[metric], metrics(denoise(head))[metric]
    row = {"base": old, "head": new, "ratio": new / max(old, 1), "guard": None, "verdict": "same"}
    high, low = max(old, new), max(min(old, new), 1)
    if high / low - 1 > FLOOR[name] and high - low > MIN_DELTA_NS[name]:
        slower = new > old
        row["guard"] = guard(head, base, metric) if slower else guard(base, head, metric)
        word = "slower" if slower else "faster"
        row["verdict"] = word if row["guard"] - 1 > FLOOR[name] else "maybe-" + word
    return row


def judge_time(base, head):
    """逐刻样本的三个指标。"""
    return {m: judge_metric(m, m, base, head) for m in METRICS}


def judge_setup(base, head):
    """建场景耗时：每轮只有一个值，当作只有一刻的样本处理。"""
    return judge_metric("setup", "mean", [[v] for v in base], [[v] for v in head])


def judge_exact(name, old, new):
    """分配次数与字节是确定量，不做显著性判断，只看相对与绝对变化。"""
    verdict = "same"
    if abs(new - old) >= MIN_EXACT_DELTA[name] and abs(new - old) > EXACT_FLOOR * old:
        verdict = "slower" if new > old else "faster"
    return {"base": old, "head": new, "ratio": new / old if old else None, "guard": None, "verdict": verdict}


def raw_tail_ratio(base, head):
    """两侧“单轮原始 P99”的中位数之比。逐刻取最小会抹掉位置随机的卡顿，靠它提示。"""
    old, new = (median(percentile(r, 990) for r in side) for side in (base, head))
    return new / max(old, 1) if abs(new - old) > MIN_DELTA_NS["p99"] else 1.0
