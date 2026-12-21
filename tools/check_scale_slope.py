"""读取 mw-game/scale-curve/v2 报告，给出每个子系统的分段斜率与曲率。

斜率取对数坐标下相邻两档的增长指数：1 表示线性，2 表示平方。
低段 s_low 来自前两档，高段 s_high 来自后两档，曲率 d_s = s_high - s_low。
分配次数斜率为主信号，耗时斜率为辅（缓存层级会让耗时出现阶跃）。
默认只报告，退出码为 0；加 --fail-above 才在分配斜率超限时失败。
"""

import argparse
import json
import math
import sys

FORMAT = "mw-game/scale-curve/v2"


def exponent(n0, v0, n1, v1):
    """相邻两档的增长指数；数值缺失或非正时返回 None。"""
    if min(n0, n1, v0, v1) <= 0 or n0 == n1:
        return None
    return math.log(v1 / v0) / math.log(n1 / n0)


def segments(tiers, key):
    """按 key 取每档数值，返回各相邻档的指数列表。"""
    values = [(t["n"], key(t)) for t in tiers]
    return [exponent(a[0], a[1], b[0], b[1]) for a, b in zip(values, values[1:])]


def summarize(case):
    """一个子系统的分段斜率、曲率，分配与耗时各一份。"""
    tiers = sorted(case["tiers"], key=lambda t: t["n"])
    out = {"name": case["name"], "unit": case["unit"], "tiers": len(tiers)}
    for label, key in (
        ("allocs", lambda t: t.get("allocs_per_step", 0)),
        ("time", lambda t: t["step"].get("mean_ns", t["step"]["median_ns"])),
    ):
        segs = segments(tiers, key)
        low = segs[0] if segs else None
        high = segs[-1] if len(segs) > 1 else None
        out[label] = {
            "s_low": low,
            "s_high": high,
            "curvature": None if low is None or high is None else high - low,
        }
    return out


def load(path):
    with open(path, encoding="utf-8") as f:
        doc = json.load(f)
    if doc.get("format") != FORMAT:
        raise ValueError(f"不是 {FORMAT} 报告")
    return doc


def fmt(value):
    return "  -  " if value is None else f"{value:5.2f}"


def render(rows):
    lines = ["| 子系统 | 单位 | 档数 | 分配 s_low | 分配 s_high | 分配 Δs | 耗时 s_low | 耗时 s_high | 耗时 Δs |",
             "| --- | --- | --- | --- | --- | --- | --- | --- | --- |"]
    for r in rows:
        a, t = r["allocs"], r["time"]
        cells = [r["name"], r["unit"], str(r["tiers"])]
        cells += [fmt(a["s_low"]), fmt(a["s_high"]), fmt(a["curvature"])]
        cells += [fmt(t["s_low"]), fmt(t["s_high"]), fmt(t["curvature"])]
        lines.append("| " + " | ".join(cells) + " |")
    return "\n".join(lines)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("report", help="scale-curve JSON 文件")
    parser.add_argument("--json", help="另存分段斜率为 JSON")
    parser.add_argument("--fail-above", type=float, help="任一子系统的分配高段斜率超过该值时失败")
    args = parser.parse_args(argv)
    rows = [summarize(c) for c in load(args.report)["cases"]]
    print(render(rows))
    if args.json:
        with open(args.json, "w", encoding="utf-8") as f:
            json.dump({"format": "mw-game/scale-slope/v1", "cases": rows}, f, ensure_ascii=False, indent=2)
    if args.fail_above is not None:
        bad = [r["name"] for r in rows if (r["allocs"]["s_high"] or 0) > args.fail_above]
        if bad:
            print("分配斜率超限：" + "、".join(bad), file=sys.stderr)
            return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
