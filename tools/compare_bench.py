"""在同一台机器上交替测两个版本，判定后者是否退化。

  python3 -B tools/compare_bench.py --base origin/main            当前工作区对比 origin/main
  python3 -B tools/compare_bench.py --base origin/main --only machines_trunk --rounds 8
  python3 -B tools/compare_bench.py --base-file tools/perf-baseline.json   夜间运行用的固定基线
  python3 -B tools/compare_bench.py --self-check                  判定器自检

退出码：0 没有退化，1 有确认的退化，2 自检不符合预期或参数错误，3 有变慢但不确定，
4 没测完（构建失败、取不到基线等）。读法见 docs/guides/scale-bench.md。
"""

import argparse
import json
import signal
import sys
import tempfile
import traceback
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bench_exec  # noqa: E402
import bench_judge  # noqa: E402
import check_scale_slope  # noqa: E402

FORMAT = "mw-game/bench-compare/v1"


class ProbeSide:
    """自检用：同一个示例，按注入的退化方式启动。"""

    def __init__(self, side, kind):
        self.side, self.kind = side, kind

    def launch(self, _case, flags, cpus):
        return self.side.launch("machines_star", [*flags, "--probe", self.kind], cpus)


def self_check(rounds, cpus):
    """原样重跑必须持平，三种已知退化必须被抓出。"""
    side = bench_exec.Side("probe", bench_exec.ROOT, bench_exec.SUITES[:1])
    ok = True
    for kind, want in (("none", None), ("slower", "mean"), ("quadratic", "p99"), ("alloc", "allocs")):
        pair = [ProbeSide(side, "none"), ProbeSide(side, kind)]
        _, rows = bench_judge.measure_pair(pair, "selfcheck_probe", rounds, [], cpus)
        print(bench_judge.render_compare(rows))
        verdicts = [r["metrics"][want]["verdict"] == "slower" for r in rows] if want else [not bench_judge.regressions(rows)]
        print(f"自检 {kind}：{'符合预期' if all(verdicts) else '不符合预期'}", flush=True)
        ok &= all(verdicts)
    return 0 if ok else 2


def pick_cases(base, head, only):
    """两侧都有的场景。点名的场景缺了要报错，不能静默少测。"""
    both = [c for c in head.cases if c in base.cases]
    missing = sorted(set(only or []) - set(both))
    if missing:
        raise ValueError("没有这些场景：" + "、".join(missing))
    return [c for c in both if not only or c in only]


def measure(args, cpus, reason, out):
    ref = args.base or json.loads(Path(args.base_file).read_text(encoding="utf-8"))["commit"]
    only = args.only.split(",") if args.only else None
    flags = ["--full"] if args.full else []
    flags += ["--max-n", str(args.max_n)] if args.max_n else []
    with tempfile.TemporaryDirectory(prefix="mw-bench-") as tmp:
        where = Path(tmp) / "tree"
        try:
            commit = bench_exec.checkout(ref, where, overlay=not args.base_scenes)
            sides = [bench_exec.Side("base", where, only=only), bench_exec.Side("head", bench_exec.ROOT, only=only)]
            doc = {
                "format": FORMAT, "base": commit, "head": bench_exec.git("rev-parse", "HEAD"),
                "head_dirty": bool(bench_exec.git("status", "--porcelain", "--untracked-files=no")),
                "full": args.full, "rounds": args.rounds, "system": bench_exec.machine(cpus, reason),
                "rows": [], "base_cases": [], "cases": [],
            }
            for case in pick_cases(*sides, only):
                print(f"测量 {case}（每侧 {args.rounds} 轮）", flush=True)
                pair, rows = bench_judge.measure_pair(sides, case, args.rounds, flags, cpus)
                if sides[0].same_binary(sides[1], case):
                    for row in rows:
                        row["note"] += " 两侧二进制相同"
                doc["rows"] += rows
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
        "判定：" + bench_judge.headline(doc["rows"]),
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
    if bench_judge.regressions(doc["rows"]):
        return 1
    return 3 if bench_judge.listed(doc["rows"], "maybe-slower") else 0


if __name__ == "__main__":
    # 被终止时也走 finally，清掉临时工作树。
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(4))
    try:
        sys.exit(main())
    except Exception:
        traceback.print_exc()
        sys.exit(4)
