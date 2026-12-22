#!/usr/bin/env python3
"""废弃旧名检查：仓库里再出现改过的物品、方块键就报错，并说出新名。

用法：python3 -B tools/check_retired_names.py
名单在 tools/retired-names.txt。改名之前开的 PR 带着旧名合进来，单看各自的检查是绿的，
合起来主干就红；这项几秒跑完，PR 检查和 premerge.py 都跑它。
"""

import re
import subprocess
import sys
from pathlib import Path

LIST = "tools/retired-names.txt"
# 名单本身和本检查的测试里必须写旧名。
EXEMPT = {LIST, "tools/test_check_retired_names.py"}
BINARY = {".png", ".wav", ".ogg", ".jpg", ".gif", ".webp", ".ttf", ".bin", ".zip", ".gz"}
WORD = "A-Za-z0-9_"


def load(text):
    """返回 `{旧名: 新名}`；前缀条目保留结尾的 *。"""
    rows = (line.split() for line in text.splitlines() if line.strip() and not line.startswith("#"))
    return {old: new for old, new in rows}


def pattern(table):
    """整词匹配全部旧名；前缀条目匹配到前缀为止。长的排前面。"""
    parts = []
    for old in sorted(table, key=len, reverse=True):
        parts.append(re.escape(old[:-1]) if old.endswith("*") else re.escape(old) + f"(?![{WORD}])")
    return re.compile(f"(?<![{WORD}])(?:{'|'.join(parts)})")


def replacement(table, found):
    return table[found] if found in table else table[found + "*"].rstrip("*") + "…"


def scan(root, files, table):
    """返回 `(文件, 行号, 旧名, 新名)`。文件名里的旧名记在第 0 行。"""
    rx, hits = pattern(table), []
    for name in files:
        path = root / name
        if name in EXEMPT or not path.is_file():
            continue
        for found in rx.findall(path.stem):
            hits.append((name, 0, found, replacement(table, found)))
        if path.suffix in BINARY:
            continue
        text = path.read_text(encoding="utf-8", errors="ignore")
        if not rx.search(text):
            continue
        for number, line in enumerate(text.splitlines(), 1):
            hits.extend((name, number, found, replacement(table, found)) for found in rx.findall(line))
    return hits


def main():
    root = Path(__file__).resolve().parents[1]
    table = load((root / LIST).read_text(encoding="utf-8"))
    listed = subprocess.run(["git", "ls-files", "-z"], cwd=root, capture_output=True, text=True, check=True)
    hits = scan(root, [f for f in listed.stdout.split("\0") if f], table)
    for name, number, old, new in hits[:50]:
        print(f"{name}:{number}: {old} 已改名，请用 {new}")
    if hits:
        print(f"共 {len(hits)} 处废弃旧名（名单见 {LIST}）")
        return 1
    print("没有废弃的旧名")
    return 0


if __name__ == "__main__":
    sys.exit(main())
