"""把两侧多轮样本变成判定与报告。耗时退化要两批独立启动都判出同一方向才算数。"""

import bench_stats as stats
from bench_exec import collect

MARK = {"slower": "**退化**", "faster": "变快", "maybe-slower": "变慢？", "maybe-faster": "变快？", "same": "持平"}
RAW_TAIL_HINT = 1.5


def curve_case(series):
    """一侧一个场景的统计结果，字段同时供 check_scale_slope.py 读取。"""
    tiers = []
    for n, kept in sorted(series.tiers.items()):
        extra = {k: v for k, v in kept.items() if k not in ("rounds", "setups")}
        extra["allocs_per_step"] = kept.get("allocs", 0)
        tiers.append({"n": n, "setup_ns": min(kept["setups"]), "step": stats.summarize(kept["rounds"]), **extra})
    return {**series.meta, "tiers": tiers}


def compare_case(base, head):
    """逐档比较。工作量不同的档位标明原因，不判耗时。"""
    rows = []
    for n in sorted(base.tiers.keys() | head.tiers.keys()):
        old, new = base.tiers.get(n), head.tiers.get(n)
        row = {"name": (head.meta or base.meta)["name"], "n": n, "metrics": {}, "note": ""}
        row |= {k: (new or old).get(k) for k in ("warmup", "ticks")}
        rows.append(row)
        if old is None or new is None:
            row["note"] = "只有一侧有此档"
            continue
        if (old["warmup"], old["ticks"]) != (new["warmup"], new["ticks"]):
            row["note"] = "刻数安排不同，不可比"
            continue
        if old["digest"] != new["digest"]:
            row["note"] = "末状态摘要不同：规则或存档格式变了，耗时含工作量变化"
        found = row["metrics"] = stats.judge_time(old["rounds"], new["rounds"])
        found["setup"] = stats.judge_setup(old["setups"], new["setups"])
        for name in stats.EXACT:
            if name in old and name in new:
                found[name] = stats.judge_exact(name, old[name], new[name])
        tail = row["raw_p99_ratio"] = stats.raw_tail_ratio(old["rounds"], new["rounds"])
        if tail > RAW_TAIL_HINT and found["p99"]["verdict"] == "same":
            row["note"] += f" 原始 P99 ×{tail:.2f}：可能有位置随机的卡顿，也可能是机器干扰"
    return rows


def timed(rows):
    """全部耗时指标，逐个给出 (规模, 指标名, 结果)。"""
    return [(r["n"], name, m) for r in rows for name, m in r["metrics"].items() if name not in stats.EXACT]


def merge(pooled, batches):
    """数值取全部轮次合并的结果，结论取各批的多数：同方向显著至少两批、且幅度够大才算数。"""
    votes = [{(n, name): m["verdict"] for n, name, m in timed(rows)} for rows in batches]
    for n, name, m in timed(pooled):
        seen = [v.get((n, name)) for v in votes]
        settled = [w for w in ("slower", "faster") if seen.count(w) >= 2]
        old, new = max(m["base"], 1), max(m["head"], 1)
        # 合并后的方向也要一致，幅度也要够：各批投票与合并数值相反时，机器状态变过，不能定论。
        if settled and (new / old if settled[0] == "slower" else old / new) - 1 > stats.CONFIRM[name]:
            m["verdict"] = settled[0]
        elif m["verdict"] != "same":
            # 合并后仍过线才算拿不准；单批过线而合并后持平，是那一批的偶然。
            m["verdict"] = "maybe-slower" if m["head"] > m["base"] else "maybe-faster"
        m["batches"] = seen


def measure_pair(sides, case, rounds, flags, cpus):
    """测一个场景并判定，返回 (两侧 Series, 判定行)。

    首批没有任何耗时变化过线就结束；否则独立再测一批，仍有一票之差的再测第三批。
    """
    pair = collect(sides, case, rounds, flags, cpus)
    batches = [compare_case(*pair)]
    while len(batches) < 3 and undecided(batches):
        print(f"  {case}: 耗时变化过线，另起第 {len(batches) + 1} 批独立复现", flush=True)
        extra = collect(sides, case, rounds, [*flags, "--time-only"], cpus)
        batches.append(compare_case(*extra))
        for kept, more in zip(pair, extra, strict=True):
            kept.extend(more)
    rows = compare_case(*pair)
    merge(rows, batches)
    return pair, rows


def undecided(batches):
    """还需不需要再测一批。"""
    if len(batches) == 1:
        return any(m["verdict"] != "same" for _, _, m in timed(batches[0]))
    seen = {}
    for rows in batches:
        for n, name, m in timed(rows):
            seen.setdefault((n, name), []).append(m["verdict"])
    return any(v.count(w) == 1 for v in seen.values() for w in ("slower", "faster"))


def listed(rows, verdict):
    """给定结论的条目，写成一行一条的短语。"""
    out = []
    for r in rows:
        for name, m in r["metrics"].items():
            if m["verdict"] == verdict:
                change = f"×{m['ratio']:.2f}" if m["ratio"] else "从零增加"
                out.append(f"{r['name']} n={r['n']} {stats.NAMES[name]} {change}")
    return out


def regressions(rows):
    return listed(rows, "slower")


def headline(rows):
    """一句话结论。拿不准的变慢必须写出来，不能算作没有退化。"""
    bad, maybe = regressions(rows), listed(rows, "maybe-slower")
    text = "**退化** " + "；".join(bad) if bad else "没有确认的退化"
    return text + (f"。另有 {len(maybe)} 项变慢但不确定：" + "；".join(maybe) if maybe else "") + "。"


def _cell(name, m):
    if m is None:
        return "-"
    scale, unit, digits = {"allocs": (1, "", 1), "bytes": (1024, "K", 1)}.get(name, (1e6, "ms", 3))
    ratio = f"×{m['ratio']:.3f}" if m["ratio"] is not None else "×-"
    text = f"{m['base'] / scale:.{digits}f}→{m['head'] / scale:.{digits}f}{unit} {ratio}"
    return text if m["verdict"] == "same" else f"{text} {MARK[m['verdict']]}"


def render_compare(rows):
    names = ("allocs", "bytes", "mean", "p50", "p99", "setup")
    lines = ["| 子系统 | 规模 | " + " | ".join(stats.NAMES[n] for n in names) + " | 备注 |", "| --- " * 9 + "|"]
    for r in rows:
        cells = [_cell(n, r["metrics"].get(n)) for n in names]
        lines.append("| " + " | ".join([r["name"], str(r["n"]), *cells, r["note"].strip()]) + " |")
    return "\n".join(lines)


def render_curve(cases):
    lines = ["| 子系统 | 规模 | P50 | P99 | P99 离散 | 原始 P99 | 原始 P999 | 最大 | 抖动 | 分配/刻 |", "| --- " * 10 + "|"]
    ms = lambda v: "-" if v is None else f"{v / 1e6:.3f}ms"  # noqa: E731
    for c in cases:
        for t in c["tiers"]:
            s, spread = t["step"], t["step"]["spread"]["p99"]
            cells = [c["name"], str(t["n"]), ms(s["median_ns"]), ms(s["p99_ns"])]
            cells += ["-" if spread is None else f"±{spread:.1%}", ms(s["raw_p99_ns"]), ms(s["raw_p999_ns"])]
            cells += [ms(s["max_ns"]), ms(s["jitter_ns"]), f"{t.get('allocs', 0):.1f}"]
            lines.append("| " + " | ".join(cells) + " |")
    return "\n".join(lines)
