"""在同一台机器上交替测两个版本，判定后者是否退化。

  python3 -B tools/compare_bench.py --base origin/main            当前工作区对比 origin/main
  python3 -B tools/compare_bench.py --base origin/main --only machines_trunk --rounds 8
  python3 -B tools/compare_bench.py --base-file tools/perf-baseline.json   夜间运行用的固定基线
  python3 -B tools/compare_bench.py --self-check                  判定器自检

退出码：0 没有退化，1 有确认的退化，2 自检不符合预期或参数错误，3 有变慢但不确定，
4 没测完（构建失败、取不到基线、有场景在基线上构建不了等）。读法见 docs/guides/scale-bench.md。
"""

import argparse
import json
import signal
import sys
import tempfile
import traceback
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bench_count  # noqa: E402
import bench_exec  # noqa: E402
import bench_judge  # noqa: E402
import check_scale_slope  # noqa: E402

FORMAT = "mw-game/bench-compare/v1"


class ProbeSide:
    """自检用：同一个示例，按注入的退化方式启动。"""

    def __init__(self, side, kind):
        self.side, self.kind = side, kind

    def command(self, _case, flags):
        return self.side.command("machines_star", [*flags, "--probe", self.kind])

    def launch(self, _case, flags, cpus):
        return self.side.launch("machines_star", [*flags, "--probe", self.kind], cpus)


def self_check(rounds, cpus):
    """原样重跑必须持平，已知退化必须被抓出，且核对指令数之后仍是退化。"""
    side = bench_exec.Side("probe", bench_exec.ROOT, bench_exec.SUITES[:1])
    ok, clean = True, []
    for kind, want in (("none", None), ("slower", "mean"), ("quadratic", "p99"), ("alloc", "allocs"),
                       ("rare", "mean"), ("spike", "p99")):
        pair = [ProbeSide(side, "none"), ProbeSide(side, kind)]
        _, rows = bench_judge.measure_pair(pair, "selfcheck_probe", rounds, [], cpus)
        bench_count.Recheck()(rows, pair)
        print(bench_judge.render_compare(rows))
        verdicts = [r["metrics"][want]["verdict"] == "slower" for r in rows] if want else [not bench_judge.regressions(rows)]
        print(f"自检 {kind}：{'符合预期' if all(verdicts) else '不符合预期'}", flush=True)
        ok &= all(verdicts)
        clean = rows if kind == "none" else clean
    # 反过来，指令没变多的“退化”必须降为告警。
    for row in clean:
        row["metrics"]["mean"]["verdict"] = "slower"
    recheck = bench_count.Recheck()
    recheck(clean, [ProbeSide(side, "none")] * 2)
    lowered = not bench_judge.regressions(clean)
    print("自检 指令数：" + ("符合预期" if lowered else "不符合预期" if recheck.ready else "没有 valgrind，跳过"), flush=True)
    return 0 if ok and (lowered or not recheck.ready) else 2


def pick_cases(base, head, only):
    """返回 (能测的场景, 基线上没有因而测不了的场景)。当前版本里没有的名字算写错，直接报错。"""
    unknown = sorted(set(only or []) - head.cases.keys())
    if unknown:
        raise ValueError("没有这些场景：" + "、".join(unknown))
    wanted = [c for c in head.cases if not only or c in only]
    return [c for c in wanted if c in base.cases], [c for c in wanted if c not in base.cases]


def exit_code(doc):
    """确认的退化优先；有场景没测成就不能算通过。"""
    if bench_judge.regressions(doc["rows"]):
        return 1
    if doc["skipped"] or doc["empty"] or not doc["rows"]:
        return 4
    return 3 if bench_judge.listed(doc["rows"], "maybe-slower") else 0


def measure(args, cpus, reason, out):
    ref = args.base or json.loads(Path(args.base_file).read_text(encoding="utf-8"))["commit"]
    only = args.only.split(",") if args.only else None
    flags = ["--full"] if args.full else []
    flags += ["--max-n", str(args.max_n)] if args.max_n else []
    with tempfile.TemporaryDirectory(prefix="mw-bench-") as tmp:
        where = Path(tmp) / "tree"
        try:
            commit = bench_exec.checkout(ref, where, overlay=not args.base_scenes)
            sides = [
                bench_exec.Side("base", where, only=only, optional=True),
                bench_exec.Side("head", bench_exec.ROOT, only=only),
            ]
            cases, skipped = pick_cases(*sides, only)
            doc = {
                "format": FORMAT, "base": commit, "head": bench_exec.git("rev-parse", "HEAD"),
                "head_dirty": bool(bench_exec.git("status", "--porcelain", "--untracked-files=no")),
                "full": args.full, "rounds": args.rounds, "system": bench_exec.machine(cpus, reason),
                "skipped": skipped, "empty": [],
                "rows": [], "base_cases": [], "cases": [],
            }
            recheck = bench_count.Recheck()
            for case in cases:
                print(f"测量 {case}（每侧 {args.rounds} 轮）", flush=True)
                pair, rows = bench_judge.measure_pair(sides, case, args.rounds, flags, cpus)
                if sides[0].same_binary(sides[1], case):
                    for row in rows:
                        row["note"] += " 两侧二进制相同"
                recheck(rows, sides)
                doc["rows"] += rows
                if only and not rows:
                    doc["empty"].append(case)
                for key, series in zip(("base_cases", "cases"), pair, strict=True):
                    doc[key].append(bench_judge.curve_case(series))
                save(doc, out)
        finally:
            bench_exec.drop_checkout(where)
    return doc


def save(doc, out):
    """每测完一个场景就落盘，中途出错不丢已测的部分。"""
    out.mkdir(parents=True, exist_ok=True)
    (out / "compare.json").write_text(json.dumps(doc, ensure_ascii=False, indent=2), encoding="utf-8")
    (out / "report.md").write_text(render(doc), encoding="utf-8")


def render(doc):
    system = doc["system"]
    pinned = f"绑核 {system['pinned']}" if system["pinned"] else f"未绑核（{system['unpinned_reason']}）"
    slopes = [check_scale_slope.summarize(c) for c in doc["cases"]]
    return "\n\n".join([
        "# 性能对比", f"基线 `{doc['base'][:12]}`，当前 `{doc['head'][:12]}`{'（含未提交改动）' if doc['head_dirty'] else ''}，"
        f"每批每侧 {doc['rounds']} 轮，{pinned}，{system['cpu']}，{system['rustc']}。",
        *(["**没测完**：基线上构建不了 " + "、".join(doc["skipped"]) + "，构建错误见日志。"] if doc["skipped"] else []),
        *(["**没测完**：点名的 " + "、".join(doc["empty"]) + " 没有不超过 --max-n 的档位。"] if doc["empty"] else []),
        "判定：" + (bench_judge.headline(doc["rows"]) if doc["rows"] else "没有测到任何场景。"),
        bench_judge.render_compare(doc["rows"]), "## 当前版本的分布", bench_judge.render_curve(doc["cases"]),
        "## 规模斜率", check_scale_slope.render(slopes),
    ]) + "\n"


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    side = parser.add_mutually_exclusive_group(required=True)
    side.add_argument("--base", help="基线提交、分支或标签")
    side.add_argument("--base-file", help="基线文件，取其中的 commit")
    side.add_argument("--self-check", action="store_true", help="用注入的已知退化检查判定器")
    parser.add_argument("--rounds", type=int, default=5, help="每批每侧启动次数，至少 4")
    parser.add_argument("--only", help="只测这些场景，逗号分隔")
    parser.add_argument("--full", action="store_true", help="追加更高规模档")
    parser.add_argument("--max-n", type=int, help="跳过更大的档")
    parser.add_argument("--pin", default="auto", help="auto、off 或核列表（多线程场景用，如 0-3）")
    parser.add_argument("--base-scenes", action="store_true", help="基线用它自己的场景源码，不换成当前版本的（仅限已含本方法的提交）")
    parser.add_argument("--out-dir", default="target/bench-compare")
    args = parser.parse_args(argv)
    if args.rounds < 4:
        parser.error("每侧至少 4 轮，否则分不清快慢两态的机器状态")
    cpus, reason = bench_exec.pick_cpus(args.pin)
    if args.self_check:
        return self_check(args.rounds, cpus)
    doc = measure(args, cpus, reason, bench_exec.ROOT / args.out_dir)
    print(render(doc))
    print(f"报告目录：{bench_exec.ROOT / args.out_dir}")
    return exit_code(doc)


if __name__ == "__main__":
    # 被终止时也走 finally，清掉临时工作树。
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(4))
    try:
        sys.exit(main())
    except Exception:
        traceback.print_exc()
        sys.exit(4)
