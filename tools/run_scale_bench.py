"""一条命令跑完三个工作区的规模基准并生成报告。

产物写入 --out-dir：scale-curve.json（合并的曲线）、mem-slope.jsonl（内存斜率）、
mixed-factory*.json（混合工厂分项耗时）、scale-slope.json 与 report.md。默认档位不超时、不爆内存；--full 追加更高档。
内存短测的正常门禁上涨或检测器自检未报警、混合工厂不同线程数状态不一致或分配超限时，本脚本以非零状态退出。
"""

import argparse
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_scale_slope  # noqa: E402


def cargo(workspace, args):
    cmd = ["cargo", "run", "--release", "--locked", *args]
    print("+", " ".join(cmd), f"(cwd={workspace.relative_to(ROOT) or '.'})", flush=True)
    return subprocess.run(cmd, cwd=workspace, check=False).returncode


def merge_curves(parts, full):
    """把各工作区的曲线合并为一份；system 取第一份里有的。"""
    system = next((p["system"] for p in parts if "system" in p), {})
    cases = [c for p in parts for c in p["cases"]]
    return {"format": check_scale_slope.FORMAT, "full": full, "system": system, "cases": cases}


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out-dir", default="target/scale-bench")
    parser.add_argument("--full", action="store_true", help="追加修复前仍可跑的更高档")
    parser.add_argument("--steps", type=int, default=20, help="每档测量步数")
    parser.add_argument("--skip-mem", action="store_true", help="不跑内存斜率短测")
    parser.add_argument("--skip-curve", action="store_true", help="不跑规模曲线")
    parser.add_argument("--skip-mixed", action="store_true", help="不跑混合工厂")
    args = parser.parse_args(argv)
    out = (ROOT / args.out_dir).resolve()
    out.mkdir(parents=True, exist_ok=True)
    flags = ["--full"] if args.full else []
    failed = False

    if not args.skip_curve:
        root_json, net_json = out / "curve-root.json", out / "curve-network.json"
        steps = ["--steps", str(args.steps)]
        failed |= cargo(ROOT, ["-p", "mw-headless", "--example", "scale_curve", "--", *flags, *steps, "--out", str(root_json)]) != 0
        failed |= cargo(ROOT / "network", ["--example", "publish_curve", "--", *flags, *steps, "--out", str(net_json)]) != 0
        parts = [json.loads(p.read_text(encoding="utf-8")) for p in (root_json, net_json) if p.exists()]
        merged = merge_curves(parts, args.full)
        (out / "scale-curve.json").write_text(json.dumps(merged, ensure_ascii=False, indent=2), encoding="utf-8")
        rows = [check_scale_slope.summarize(c) for c in merged["cases"]]
        (out / "scale-slope.json").write_text(json.dumps({"format": "mw-game/scale-slope/v1", "cases": rows}, ensure_ascii=False, indent=2), encoding="utf-8")
        (out / "report.md").write_text("# 规模曲线分段斜率\n\n" + check_scale_slope.render(rows) + "\n", encoding="utf-8")

    if not args.skip_mixed:
        sizes = "1000,10000,100000" if args.full else "1000,10000"
        for storage, name in (([], "mixed-factory.json"), (["--no-storage"], "mixed-factory-no-storage.json")):
            failed |= cargo(ROOT, ["-p", "mw-headless", "--example", "mixed_factory", "--", "--sizes", sizes, *storage, "--check", "--out", str(out / name)]) != 0

    if not args.skip_mem:
        lines = []
        runs = [
            (ROOT, ["-p", "mw-headless", "--example", "mem_slope"], "mem-root.jsonl"),
            (ROOT / "network", ["--example", "mem_slope"], "mem-network.jsonl"),
            (ROOT / "client", ["-p", "mw-play", "--example", "mem_slope"], "mem-client.jsonl"),
        ]
        for workspace, base, name in runs:
            path = out / name
            failed |= cargo(workspace, [*base, "--", "--check", "--out", str(path)]) != 0
            if path.exists():
                lines += path.read_text(encoding="utf-8").splitlines()
        (out / "mem-slope.jsonl").write_text("\n".join(lines) + "\n", encoding="utf-8")

    report = out / "report.md"
    if report.exists():
        print(report.read_text(encoding="utf-8"))
    print(f"报告目录：{out}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
