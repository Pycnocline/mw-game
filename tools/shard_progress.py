"""内容分片进度报告：登记册各类别有多少 id 已有分片，哪些还没做。

只读 crates/mw-content/data/shard-plan.json 与 data/shards/*/shard.json，不依赖 Rust 构建。
"""

import argparse
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parent.parent
CONTENT = ROOT / "crates/mw-content/data"


def read_plan(content=CONTENT):
    """分组号到预期 id 列表。"""
    return json.loads((content / "shard-plan.json").read_text(encoding="utf-8"))


def read_shards(content=CONTENT):
    """分组号到分片里已有的 id 列表；没有分片目录时为空。"""
    found = {}
    base = content / "shards"
    if not base.is_dir():
        return found
    for path in sorted(base.glob("*/shard.json")):
        data = json.loads(path.read_text(encoding="utf-8"))
        found[path.parent.name] = [e["id"] for e in data.get("entries", [])]
    return found


def category(group):
    """分组号前缀即类别。"""
    return group.split("-", 1)[0]


def group_diff(plan, shards, group):
    """单组的 missing 与 extra，均已排序。"""
    want = set(plan.get(group, []))
    have = set(shards.get(group, []))
    return sorted(want - have), sorted(have - want)


def summary(plan, shards):
    """按类别汇总：计划 id 数、已覆盖 id 数、分组数、已完成分组数。"""
    out = {}
    for group, ids in plan.items():
        row = out.setdefault(category(group), {"planned": 0, "covered": 0, "groups": 0, "done": 0})
        missing, extra = group_diff(plan, shards, group)
        row["planned"] += len(ids)
        row["covered"] += len(ids) - len(missing)
        row["groups"] += 1
        row["done"] += int(group in shards and not missing and not extra)
    return out


def render(rows):
    """文字表格。"""
    lines = ["类别        已覆盖/计划   百分比   分组完成"]
    total = {"planned": 0, "covered": 0, "groups": 0, "done": 0}
    for cat in sorted(rows):
        r = rows[cat]
        for k in total:
            total[k] += r[k]
        pct = 100 * r["covered"] / r["planned"] if r["planned"] else 0
        lines.append(f"{cat:<10} {r['covered']:>6}/{r['planned']:<6} {pct:>6.1f}%   {r['done']}/{r['groups']}")
    pct = 100 * total["covered"] / total["planned"] if total["planned"] else 0
    lines.append(f"{'合计':<8} {total['covered']:>6}/{total['planned']:<6} {pct:>6.1f}%   {total['done']}/{total['groups']}")
    return "\n".join(lines)


def main(argv=None, content=CONTENT, out=sys.stdout):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--group", help="只看一个分组的 missing 与 extra")
    parser.add_argument("--json", action="store_true", help="输出机器可读 JSON")
    args = parser.parse_args(argv)
    plan, shards = read_plan(content), read_shards(content)
    if args.group:
        if args.group not in plan:
            print(f"未知分组 {args.group}", file=sys.stderr)
            return 2
        missing, extra = group_diff(plan, shards, args.group)
        if args.json:
            print(json.dumps({"group": args.group, "missing": missing, "extra": extra}, ensure_ascii=False), file=out)
        else:
            print(f"{args.group}: 缺 {len(missing)}，多 {len(extra)}", file=out)
            for i in missing:
                print(f"  缺 {i}", file=out)
            for i in extra:
                print(f"  多 {i}", file=out)
        return 1 if missing or extra else 0
    rows = summary(plan, shards)
    if args.json:
        print(json.dumps(rows, ensure_ascii=False, sort_keys=True), file=out)
    else:
        print(render(rows), file=out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
