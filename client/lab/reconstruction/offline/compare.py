"""复算八景静止与走动各 32 帧的得分，逐段与自研和通用算法配对比较。

运行 compare.py 逐帧报告.json 可查看表格，加 --json 输出完整结果。
输入无效返回 2。加 --require-all 后，任一段任一项未胜返回 1。
"""

import argparse
from collections import Counter
from functools import cache
from itertools import combinations_with_replacement
import json
import math
from pathlib import Path
from statistics import fmean

SCENES = (
    "dawn-meadow", "golden-village", "lamp-room", "lantern-pond",
    "misty-river", "moon-cove", "rain-valley", "red-headland",
)
PATHS = ("still", "walk")
BASELINES = ("own", "general")
METHODS = ("model", *BASELINES)
LIMITS = {"psnr_db": (0, 120), "ssim": (-1, 1), "temporal_mae": (0, 2)}
FRAMES = 32


def _require(ok, message):
    if not ok:
        raise ValueError(message)


def parse(text):
    """拒绝重名字段、非有限数与溢出，避免异常值被后续字段覆盖。"""
    def unique(pairs):
        obj = dict(pairs)
        _require(len(obj) == len(pairs), "报告存在重复字段")
        return obj

    def finite(token):
        value = float(token)
        _require(math.isfinite(value), f"非有限数 {token}")
        return value

    return json.loads(text, object_pairs_hook=unique, parse_float=finite, parse_constant=finite)


def _check(row, label, first=False):
    _require(isinstance(row, dict), f"{label} 缺少得分")
    for metric, (low, high) in LIMITS.items():
        value = row.get(metric)
        if first and metric == "temporal_mae":
            valid = metric in row and value is None
        else:
            valid = type(value) in (int, float) and low <= value <= high
        _require(valid, f"{label} 的 {metric} 无效或缺失")


def _mean(rows, reported, label):
    """先按帧、再按段等权。给出的均值只用来核对，胜负取决于重算结果。"""
    _check(reported, label)
    result = {}
    for metric in LIMITS:
        value = fmean(row[metric] for row in rows if row[metric] is not None)
        close = math.isclose(value, reported[metric], rel_tol=1e-12, abs_tol=1e-14)
        _require(close, f"{label} 的 {metric} 与逐帧重算不符")
        result[metric] = value
    return result


def _scores(clip):
    name = clip["clip"]
    _require(type(clip["frames"]) is int and clip["frames"] == FRAMES, f"{name} 须有 {FRAMES} 帧")
    _require(not clip.get("missing_baselines"), f"{name} 缺少对照")
    _require(clip.get("transitions", FRAMES - 1) == FRAMES - 1, f"{name} 缺少连续帧")
    result = {}
    for method in METHODS:
        label = f"{name}/{method}"
        frames = clip["per_frame"][method]
        _require(isinstance(frames, list) and len(frames) == FRAMES, f"{label} 逐帧数据不完整")
        for i, frame in enumerate(frames):
            _check(frame, f"{label}/{i}", first=i == 0)
            index = frame.get("index", i)
            _require(type(index) is int and index == i, f"{label} 的帧号重复或错序")
        result[method] = _mean(frames, clip["scores"][method], label)
    return result


def _validate(data):
    _require(data["split"] == "vista", "只接受八景验收结果")
    flags = ("missing_sequences", "unpaired_baselines", "insufficient_frames", "cached_approximation")
    complete = data.get("complete_vista_comparison", True) is True
    _require(complete and not any(data.get(k) for k in flags), "报告标记为不完整或近似")
    rows = data["sequences"]
    labels = {f"{s}-1-{p}": p for s in SCENES for p in PATHS}
    _require(isinstance(rows, list) and len(rows) == len(labels), "需要八景双机位共 16 段")
    index = {row["clip"]: row for row in rows}
    _require(set(index) == set(labels), "序列缺失、重复或名称不符")
    scores = {}
    for name, path in labels.items():
        _require(index[name]["path"] == path, f"{name} 的机位标记错误")
        scores[name] = _scores(index[name])
    means = {}
    for key in (*PATHS, "all"):
        group = [scores[name] for name, path in labels.items() if key in (path, "all")]
        means[key] = {
            m: _mean([row[m] for row in group], data["mean"][key][m], f"{key}/{m}")
            for m in METHODS
        }
    return scores, means


@cache
def draws(n):
    """用多项式系数还原等概率有序抽样，八景只需枚举 6435 种组合。"""
    permutations = math.factorial(n)
    return [
        (draw, permutations // math.prod(math.factorial(c) for c in Counter(draw).values()))
        for draw in combinations_with_replacement(range(n), n)
    ]


def interval(groups):
    """整景有放回重采样。取均值分布累计权重首次达到 2.5% 与 97.5% 的值。"""
    n = len(groups)
    total = n**n
    values = sorted((math.fsum(groups[i] for i in draw) / n, w) for draw, w in draws(n))
    count = 0
    low = None
    for value, weight in values:
        count += weight
        if low is None and count * 40 >= total:
            low = value
        if count * 40 >= 39 * total:
            return [low, value]
    raise RuntimeError("重采样权重异常")


def _segment(scores):
    gains = {}
    for baseline in BASELINES:
        gains[baseline] = {
            k: (scores["model"][k] - scores[baseline][k]) * (-1 if k == "temporal_mae" else 1)
            for k in LIMITS
        }
    # 每段每项独立选择较强基线，平手未胜。
    gains["best"] = {k: min(gains[b][k] for b in BASELINES) for k in LIMITS}
    wins = {k: v > 0 for k, v in gains["best"].items()}
    return dict(scores=scores, gain=gains, wins=wins, all_win=all(wins.values()))


def _paired(segments, key, base, metric):
    # 先算同景配对差，再按景抽样。总体统计里两种机位始终一起出现。
    routes = PATHS if key == "all" else (key,)
    groups = [
        fmean(segments[f"{scene}-1-{path}"]["gain"][base][metric] for path in routes)
        for scene in SCENES
    ]
    return dict(mean_gain=fmean(groups), ci95=interval(groups))


def compare(data):
    """核对报告内部一致性，返回分段胜负、各组均值和逐项改善量的区间。"""
    try:
        scores, means = _validate(data)
    except (KeyError, TypeError, AttributeError, IndexError) as error:
        raise ValueError(f"输入字段缺失或结构无效 {error}") from error
    segments = {name: _segment(row) for name, row in scores.items()}
    groups = {}
    for key, mean in means.items():
        gains = {b: {k: _paired(segments, key, b, k) for k in LIMITS} for b in (*BASELINES, "best")}
        groups[key] = dict(scores=mean, gain=gains)
    worst, wins = {}, {}
    for metric in LIMITS:
        margins = {name: s["gain"]["best"][metric] for name, s in segments.items()}
        name = min(margins, key=margins.get)
        worst[metric] = dict(clip=name, gain=margins[name])
        wins[metric] = sum(v > 0 for v in margins.values())
    count = sum(s["all_win"] for s in segments.values())
    return dict(all_pass=count == len(segments), wins_all_metrics=count, wins=wins, worst=worst,
                frames_per_clip=FRAMES, groups=groups, segments=segments)


def _display(report):
    print("逐段对较强基线的改善量，正值为胜。三列依次为 PSNR、SSIM、时间误差降幅。")
    for name, segment in report["segments"].items():
        fields = [f"{v:+.8g} {'胜' if v > 0 else '未胜'}" for v in segment["gain"]["best"].values()]
        print(f"{name:25}", "   ".join(fields))
    print(f"三项均胜 {report['wins_all_metrics']}/16")
    for k, worst in report["worst"].items():
        print(f"{k} 胜 {report['wins'][k]}/16，最差 {worst['clip']} {worst['gain']:+.8g}")
    print("均值依次为候选、自研、通用。改善量括号内为按景配对的 95% 自助区间。")
    for key, group in report["groups"].items():
        for k in LIMITS:
            print(key, k, *(f"{group['scores'][m][k]:.8g}" for m in METHODS))
            for baseline, values in group["gain"].items():
                low, high = values[k]["ci95"]
                print(f"  {baseline:8} {values[k]['mean_gain']:+.8g} [{low:+.8g}, {high:+.8g}]")


def main():
    """核对逐帧结果，输出表格或完整报告。"""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path, help="八景逐帧 JSON 文件")
    parser.add_argument("--json", action="store_true", help="输出完整 JSON")
    parser.add_argument("--require-all", action="store_true", help="任一段任一项未胜时返回 1")
    args = parser.parse_args()
    try:
        result = compare(parse(args.report.read_text(encoding="utf-8")))
    except (ValueError, OSError, RecursionError) as error:
        parser.error(str(error))
    if args.json:
        print(json.dumps(result, allow_nan=False, separators=(",", ":")))
    else:
        _display(result)
    return int(args.require_all and not result["all_pass"])


if __name__ == "__main__":
    raise SystemExit(main())
